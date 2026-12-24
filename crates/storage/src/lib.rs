//! Experimental transport for sealed objects. No passwords, encryption or format
//! decisions live here. The caller authenticates the snapshot in sorocrypt-core.
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision([u8; 32]);

impl Revision {
    /// Digest of the complete sealed head. Providers must track their own
    /// conditional write tokens separately.
    pub fn from_sha256(digest: [u8; 32]) -> Self {
        Self(digest)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Single,
    Chunked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub layout: Layout,
    pub conditional_publish: bool,
    pub create_only_blocks: bool,
    pub range_reads: bool,
}

pub trait Backend {
    fn capabilities(&self) -> Capabilities;
    fn revision(&self) -> io::Result<Option<Revision>>;
    fn read_head(&self, revision: Revision) -> io::Result<Box<dyn Read>>;
    fn read_block(&self, id: u128) -> io::Result<Box<dyn Read>>;
    fn create_block(&self, id: u128, sealed: &mut dyn Read) -> io::Result<()>;
    /// None means create only. An obsolete revision must fail without replacement.
    fn publish(&self, expected: Option<Revision>, sealed: &mut dyn Read) -> io::Result<Revision>;
}

fn changed() -> io::Error {
    io::Error::new(io::ErrorKind::AlreadyExists, "snapshot changed")
}
fn regular(path: &Path) -> io::Result<File> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    File::open(path)
}
fn stream(src: &mut dyn Read, mut out: impl Write) -> io::Result<Revision> {
    let mut hash = Sha256::new();
    let mut buf = vec![0; 65536];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    Ok(Revision(hash.finalize().into()))
}

/// Dedicated private directory for one local replica. Do not mix direct core
/// writes with transport writes. The lock coordinates instances of this adapter.
#[derive(Clone)]
pub struct Local {
    root: PathBuf,
    layout: Layout,
}
impl Local {
    pub fn create(root: &Path, layout: Layout) -> io::Result<Self> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(root)?;
        let mut marker = File::create_new(root.join(".publish.lock"))?;
        marker.write_all(&[u8::from(layout == Layout::Chunked)])?;
        marker.sync_all()?;
        Self::open(root, layout)
    }
    pub fn open(root: &Path, layout: Layout) -> io::Result<Self> {
        if !fs::symlink_metadata(root)?.is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut marker = [0];
        regular(&root.join(".publish.lock"))?.read_exact(&mut marker)?;
        if marker[0] != u8::from(layout == Layout::Chunked) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            root: root.into(),
            layout,
        })
    }
    fn head(&self) -> PathBuf {
        self.root.join(match self.layout {
            Layout::Single => "single.soro",
            Layout::Chunked => "index",
        })
    }
    fn block(&self, id: u128) -> io::Result<PathBuf> {
        if self.layout != Layout::Chunked {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(self.root.join(format!("{id:032x}")))
    }
    fn stage(&self, src: &mut dyn Read) -> io::Result<(NamedTempFile, Revision)> {
        let mut tmp = NamedTempFile::new_in(&self.root)?;
        let revision = stream(src, &mut tmp)?;
        tmp.as_file().sync_all()?;
        if tmp.as_file().metadata()?.len() == 0
            || stream(&mut tmp.reopen()?, io::sink())? != revision
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((tmp, revision))
    }
    fn sync(&self) -> io::Result<()> {
        #[cfg(unix)]
        File::open(&self.root)?.sync_all()?;
        Ok(())
    }
}
impl Backend for Local {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            layout: self.layout,
            conditional_publish: true,
            create_only_blocks: self.layout == Layout::Chunked,
            range_reads: false,
        }
    }
    fn revision(&self) -> io::Result<Option<Revision>> {
        match regular(&self.head()) {
            Ok(mut file) => stream(&mut file, io::sink()).map(Some),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn read_head(&self, revision: Revision) -> io::Result<Box<dyn Read>> {
        let mut file = regular(&self.head())?;
        if stream(&mut file, io::sink())? != revision {
            return Err(changed());
        }
        file.rewind()?;
        Ok(Box::new(file))
    }
    fn read_block(&self, id: u128) -> io::Result<Box<dyn Read>> {
        Ok(Box::new(regular(&self.block(id)?)?))
    }
    fn create_block(&self, id: u128, sealed: &mut dyn Read) -> io::Result<()> {
        let target = self.block(id)?;
        let (file, _) = self.stage(sealed)?;
        file.persist_noclobber(target)?;
        self.sync()
    }
    fn publish(&self, expected: Option<Revision>, sealed: &mut dyn Read) -> io::Result<Revision> {
        let (file, next) = self.stage(sealed)?;
        let lock = File::options()
            .write(true)
            .open(self.root.join(".publish.lock"))?;
        lock.lock()?;
        if self.revision()? != expected {
            return Err(changed());
        }
        if expected.is_some() {
            file.persist(self.head())?;
        } else {
            file.persist_noclobber(self.head())?;
        }
        self.sync()?;
        Ok(next)
    }
}

/// Transfer the immutable records selected by the authenticated manifest first.
/// A failed publish may leave unreferenced ciphertext. Never delete or overwrite
/// existing blocks on a retry. Require byte equality before reusing one.
pub fn transfer(
    source: &dyn Backend,
    revision: Revision,
    blocks: &[u128],
    target: &dyn Backend,
    expected: Option<Revision>,
) -> io::Result<Revision> {
    let caps = target.capabilities();
    if caps.layout != source.capabilities().layout
        || !caps.conditional_publish
        || (!blocks.is_empty() && !caps.create_only_blocks)
    {
        return Err(io::ErrorKind::Unsupported.into());
    }
    if target.revision()? != expected {
        return Err(changed());
    }
    let mut head = CheckedHead {
        inner: source.read_head(revision)?,
        expected: revision,
        digest: Sha256::new(),
    };
    for &id in blocks {
        match target.create_block(id, &mut source.read_block(id)?) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        // Check fresh uploads as well as retries before making them visible.
        if stream(&mut source.read_block(id)?, io::sink())?
            != stream(&mut target.read_block(id)?, io::sink())?
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    target.publish(expected, &mut head)
}

// An unexpected EOF must fail while the target is still staging the head.
struct CheckedHead {
    inner: Box<dyn Read>,
    expected: Revision,
    digest: Sha256,
}
impl Read for CheckedHead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.digest.update(&buf[..n]);
        if n == 0
            && !buf.is_empty()
            && Revision(self.digest.clone().finalize().into()) != self.expected
        {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(n)
    }
}
