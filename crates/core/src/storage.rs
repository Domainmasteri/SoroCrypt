use crate::format::BLOCK;
use anyhow::{ensure, Result};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn regular(path: &Path) -> Result<File> {
    ensure!(fs::symlink_metadata(path)?.is_file());
    Ok(File::open(path)?)
}

pub fn index(path: &Path, chunked: bool) -> PathBuf {
    if chunked {
        path.join("index")
    } else {
        path.to_owned()
    }
}

pub struct Reader {
    pub stream: BufReader<File>,
    pub directory: Option<PathBuf>,
}

impl Reader {
    pub fn new(path: &Path) -> Result<Self> {
        let meta = fs::symlink_metadata(path)?;
        ensure!(meta.is_file() || meta.is_dir());
        Ok(Self {
            stream: BufReader::new(regular(&index(path, meta.is_dir()))?),
            directory: meta.is_dir().then(|| path.to_owned()),
        })
    }

    pub fn block(&mut self, id: &str, len: usize) -> Result<Vec<u8>> {
        ensure!(len <= BLOCK + 40);
        let mut data = vec![0; len];
        if let Some(dir) = &self.directory {
            let mut file = regular(&dir.join(id))?;
            ensure!(file.metadata()?.len() == len as u64);
            file.read_exact(&mut data)?;
        } else {
            self.stream.read_exact(&mut data)?;
        }
        Ok(data)
    }

    pub fn finish(&mut self) -> Result<()> {
        ensure!(self.stream.read(&mut [0])? == 0);
        Ok(())
    }
}

pub struct Writer {
    path: PathBuf,
    replace: bool,
    body: Option<NamedTempFile>,
}

impl Writer {
    pub fn new(path: &Path, chunked: bool, replace: bool) -> Result<Self> {
        if !replace {
            ensure!(!path.try_exists()?);
            if chunked {
                fs::create_dir(path)?;
            }
        }
        let body = if chunked {
            None
        } else {
            Some(NamedTempFile::new_in(parent(path))?)
        };
        Ok(Self {
            path: path.into(),
            replace,
            body,
        })
    }

    pub fn block(&mut self, id: &str, bytes: &[u8], retained: bool) -> Result<()> {
        if let Some(body) = &mut self.body {
            body.write_all(bytes)?;
        } else if !retained {
            let mut file = File::create_new(self.path.join(id))?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        Ok(())
    }

    pub fn commit(
        self,
        header: &[u8],
        manifest: &[u8],
        keys: &crate::crypto::Keys,
        job: &crate::Job,
    ) -> Result<()> {
        let target = index(&self.path, self.body.is_none());
        let dir = parent(&target);
        let mut stage = NamedTempFile::new_in(dir)?;
        stage.write_all(header)?;
        stage.write_all(&(manifest.len() as u32).to_le_bytes())?;
        stage.write_all(manifest)?;
        if let Some(body) = &self.body {
            let mut src = body.reopen()?;
            let mut buf = vec![0; 1024 * 1024];
            loop {
                job.check()?;
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                stage.write_all(&buf[..n])?;
            }
        }
        stage.as_file().sync_all()?;
        // Authenticate the actual staged bytes before replacing any existing index.
        let mut staged = Reader {
            stream: BufReader::new(stage.reopen()?),
            directory: self.body.is_none().then(|| self.path.clone()),
        };
        crate::check_prefix(&mut staged, header, manifest)?;
        let entries = crate::decode(keys, manifest)?;
        crate::verify_blocks(&mut staged, keys, &entries, job)?;
        job.check()?;
        if self.replace {
            stage.persist(&target)?;
        } else {
            stage.persist_noclobber(&target)?;
        }
        #[cfg(unix)]
        File::open(dir)?.sync_all()?;
        Ok(())
    }
}
