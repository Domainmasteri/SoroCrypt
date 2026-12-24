mod crypto;
mod edit;
mod engine;
mod format;
mod manage;
mod preview;
mod storage;
pub use engine::{Documents, Engine, Request};
pub use format::Entry;

use anyhow::{ensure, Context, Result};
use crypto::{open, seal, Keys, HEADER};
use format::{component, new_id, validate, BLOCK, MAX_INDEX};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use storage::{parent, regular, Reader, Writer};
use zeroize::Zeroizing;

#[derive(Default)]
struct Progress {
    cancel: AtomicU64,
    done: AtomicU64,
    total: AtomicU64,
}
struct Job<'a> {
    progress: &'a Progress,
    start: u64,
}
impl Progress {
    fn begin(&self) -> Job<'_> {
        self.done.store(0, Ordering::SeqCst);
        self.total.store(0, Ordering::SeqCst);
        Job {
            progress: self,
            start: self.cancel.load(Ordering::SeqCst),
        }
    }
}
impl Job<'_> {
    fn check(&self) -> Result<()> {
        ensure!(
            self.start == self.progress.cancel.load(Ordering::SeqCst),
            "cancelled"
        );
        Ok(())
    }
    fn plan(&self, n: u64) {
        self.progress.total.store(n, Ordering::Relaxed);
    }
    fn add(&self, n: usize) {
        self.progress.done.fetch_add(n as u64, Ordering::Relaxed);
    }
}

fn space(path: &Path, required: u64) -> Result<()> {
    ensure!(
        fs2::available_space(parent(path))? >= required.saturating_add(4096),
        "space"
    );
    Ok(())
}

fn lock(path: &Path) -> Result<File> {
    ensure!(!path.is_symlink());
    let mut name = path.file_name().context("missing vault name")?.to_owned();
    name.push(".lock");
    let sidecar = parent(path).join(name);
    ensure!(!sidecar.is_symlink());
    if sidecar.try_exists()? {
        ensure!(fs::symlink_metadata(&sidecar)?.is_file());
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(sidecar)?;
    file.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
    Ok(file)
}

fn encode(keys: &Keys, entries: &[Entry]) -> Result<Vec<u8>> {
    validate(entries)?;
    let bytes = Zeroizing::new(serde_json::to_vec(entries)?);
    ensure!(bytes.len() + 40 <= MAX_INDEX, "limit");
    seal(&keys.directory, &keys.id, &bytes)
}
fn decode(keys: &Keys, manifest: &[u8]) -> Result<Vec<Entry>> {
    let json = open(&keys.directory, &keys.id, manifest)?;
    let entries: Vec<Entry> = serde_json::from_slice(&json)?;
    validate(&entries)?;
    Ok(entries)
}
fn check_prefix(reader: &mut Reader, header: &[u8], manifest: &[u8]) -> Result<()> {
    let mut stored = vec![0; header.len() + 4];
    reader.stream.read_exact(&mut stored)?;
    ensure!(
        &stored[..header.len()] == header
            && stored[header.len()..] == (manifest.len() as u32).to_le_bytes(),
        "changed"
    );
    let mut buf = [0; 8192];
    for part in manifest.chunks(buf.len()) {
        reader.stream.read_exact(&mut buf[..part.len()])?;
        ensure!(part == &buf[..part.len()], "changed");
    }
    Ok(())
}
fn verify_blocks(reader: &mut Reader, keys: &Keys, entries: &[Entry], job: &Job) -> Result<()> {
    for entry in entries {
        job.check()?;
        for (i, id) in entry.blocks.iter().enumerate() {
            job.check()?;
            let bytes = reader.block(id, entry.len_at(i) + 40)?;
            let clear = open(&keys.content, &entry.aad(keys, i), &bytes)?;
            job.add(clear.len());
        }
    }
    reader.finish()
}

struct Vault {
    path: PathBuf,
    header: Vec<u8>,
    manifest: Vec<u8>,
    entries: Vec<Entry>,
    keys: Keys,
    chunked: bool,
    readonly: bool,
}
impl Vault {
    fn load(path: &Path, password: &str) -> Result<Self> {
        Self::with_key(path, password, None)
    }
    fn with_key(path: &Path, password: &str, file: Option<&crypto::Key>) -> Result<Self> {
        Self::unlock_with(path, |h| Keys::access(h, password, file))
    }
    fn unlock_with(path: &Path, derive: impl FnOnce(&[u8]) -> Result<Keys>) -> Result<Self> {
        let mut reader = Reader::new(path)?;
        let mut header = vec![0; HEADER];
        reader.stream.read_exact(&mut header)?;
        if &header[..8] == crypto::MAGIC2 {
            header.resize(crypto::V2, 0);
            reader.stream.read_exact(&mut header[HEADER..])?;
        }
        let keys = derive(&header).context("unlock")?;
        let mut len = [0; 4];
        reader.stream.read_exact(&mut len)?;
        let n = u32::from_le_bytes(len) as usize;
        ensure!((40..=MAX_INDEX).contains(&n));
        let mut manifest = vec![0; n];
        reader.stream.read_exact(&mut manifest)?;
        let entries = decode(&keys, &manifest)?;
        Ok(Self {
            path: path.to_owned(),
            header,
            manifest,
            entries,
            keys,
            chunked: reader.directory.is_some(),
            readonly: false,
        })
    }
    fn reader(&self) -> Result<Reader> {
        let mut reader = Reader::new(&self.path)?;
        ensure!(self.chunked == reader.directory.is_some(), "changed");
        check_prefix(&mut reader, &self.header, &self.manifest)?;
        Ok(reader)
    }
    fn size(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }
    fn verify(&self, job: &Job) -> Result<()> {
        job.plan(self.size());
        verify_blocks(&mut self.reader()?, &self.keys, &self.entries, job)
    }
}

fn create_vault(path: &Path, password: &str, chunked: bool, job: &Job) -> Result<Vault> {
    create_using(path, password, chunked, job, "", None)
}
fn create_using(
    path: &Path,
    password: &str,
    chunked: bool,
    job: &Job,
    method: &str,
    file: Option<&crypto::Key>,
) -> Result<Vault> {
    let _guard = lock(path)?;
    space(path, 4096)?;
    ensure!(!path.try_exists()?, "exists");
    let keys = Keys::fresh()?;
    let header = if method.is_empty() {
        ensure!(file.is_none(), "invalid");
        keys.wrap(password)?
    } else {
        keys.wrap_v2(method, password, file)?
    };
    job.check()?;
    // Verify the actual wrapped key can authenticate the initial manifest.
    let manifest = encode(&keys, &[])?;
    let unlocked = if method.is_empty() {
        Keys::unlock(&header, password)?
    } else {
        keys
    };
    job.check()?;
    Writer::new(path, chunked, false)?.commit(&header, &manifest, &unlocked, job)?;
    Ok(Vault {
        path: path.to_owned(),
        header,
        manifest,
        entries: Vec::new(),
        keys: unlocked,
        chunked,
        readonly: false,
    })
}

pub fn create(path: &Path, password: &str, chunked: bool) -> Result<()> {
    create_vault(path, password, chunked, &Progress::default().begin()).map(drop)
}
pub fn list(path: &Path, password: &str) -> Result<Vec<Entry>> {
    Ok(Vault::load(path, password)?.entries)
}
pub fn verify(path: &Path, password: &str) -> Result<()> {
    Vault::load(path, password)?.verify(&Progress::default().begin())
}
pub fn export(path: &Path, password: &str, destination: &Path) -> Result<()> {
    Vault::load(path, password)?.export(destination, &[], None, &Progress::default().begin())
}
fn command(path: &Path, password: &str, mut request: Request) -> Result<()> {
    use zeroize::Zeroize;
    let result = Vault::load(path, password)
        .and_then(|mut v| v.edit(&request, None, &Progress::default().begin()));
    request.next.zeroize();
    result
}
pub fn convert(path: &Path, password: &str, destination: &Path, chunked: bool) -> Result<()> {
    command(
        path,
        password,
        Request {
            op: "convert".into(),
            other: destination.to_str().context("invalid")?.into(),
            chunked,
            ..Request::default()
        },
    )
}
pub fn change_password(path: &Path, password: &str, new: &str) -> Result<()> {
    command(
        path,
        password,
        Request {
            op: "change-password".into(),
            next: new.into(),
            ..Request::default()
        },
    )
}
pub fn import(path: &Path, password: &str, source: &Path) -> Result<()> {
    command(
        path,
        password,
        Request {
            op: "import".into(),
            paths: vec![source.to_str().context("invalid")?.into()],
            ..Request::default()
        },
    )
}

pub fn generate_key() -> Result<Zeroizing<[u8; 32]>> {
    Ok(Zeroizing::new(crypto::random()?))
}
fn read_key(path: &str, docs: Option<&dyn Documents>) -> Result<Option<crypto::Key>> {
    if path.is_empty() {
        return Ok(None);
    }
    let mut key = Zeroizing::new([0; 32]);
    if let Some(d) = docs {
        ensure!(d.start(path), "io");
        let bytes = Zeroizing::new(d.read(32));
        ensure!(d.end() && bytes.len() == 32, "unlock");
        key.copy_from_slice(&bytes);
    } else {
        let mut f = regular(Path::new(path))?;
        f.read_exact(&mut key[..])?;
        ensure!(f.read(&mut [0])? == 0, "unlock");
    }
    Ok(Some(key))
}
fn write_key(path: &str) -> Result<()> {
    let key = generate_key()?;
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(path)?;
    f.write_all(&key[..])?;
    f.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disk_and_cancellation_guards() {
        let dir = tempfile::tempdir().unwrap();
        assert!(space(&dir.path().join("v"), u64::MAX).is_err());
        let progress = Progress::default();
        let job = progress.begin();
        progress.cancel.fetch_add(1, Ordering::SeqCst);
        assert!(job.check().is_err());
    }
}
