mod crypto;
mod format;
mod storage;

use anyhow::{ensure, Context, Result};
use crypto::{open, seal, Keys, HEADER};
use format::{component, new_id, validate, BLOCK, MAX_INDEX};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use storage::{parent, regular, Reader, Writer};
use zeroize::Zeroizing;
pub use format::Entry;

struct Vault {
    reader: Reader,
    header: Vec<u8>,
    manifest: Vec<u8>,
    entries: Vec<Entry>,
    keys: Keys,
}

fn encode(keys: &Keys, entries: &[Entry]) -> Result<Vec<u8>> {
    validate(entries)?;
    let bytes = Zeroizing::new(serde_json::to_vec(entries)?);
    ensure!(bytes.len() + 40 <= MAX_INDEX);
    seal(&keys.directory, &keys.id, &bytes)
}

impl Vault {
    fn load(path: &Path, password: &str) -> Result<Self> {
        Self::from_reader(Reader::new(path)?, password)
    }

    fn from_reader(mut reader: Reader, password: &str) -> Result<Self> {
        let mut header = vec![0; HEADER];
        reader.stream.read_exact(&mut header)?;
        let keys = Keys::unlock(&header, password)?;
        let mut len = [0; 4];
        reader.stream.read_exact(&mut len)?;
        let n = u32::from_le_bytes(len) as usize;
        ensure!((40..=MAX_INDEX).contains(&n));
        let mut manifest = vec![0; n];
        reader.stream.read_exact(&mut manifest)?;
        let json = open(&keys.directory, &keys.id, &manifest)?;
        let entries: Vec<Entry> = serde_json::from_slice(&json)?;
        validate(&entries)?;
        Ok(Self { reader, header, manifest, entries, keys })
    }

    // One authenticated traversal for verification, export and ciphertext copies.
    fn walk(&mut self, mut copy: Option<(&mut Writer, bool)>, export: Option<&Path>) -> Result<()> {
        for entry in &self.entries {
            let mut output = None;
            if let Some(root) = export {
                let target = root.join(&entry.path);
                if entry.directory {
                    fs::create_dir(target)?;
                } else {
                    output = Some(File::create_new(target)?);
                }
            }
            for (i, id) in entry.blocks.iter().enumerate() {
                let bytes = self.reader.block(id, entry.len_at(i) + 40)?;
                let clear = open(&self.keys.content, &entry.aad(&self.keys, i), &bytes)?;
                if let Some(file) = &mut output {
                    file.write_all(&clear)?;
                }
                if let Some((writer, retained)) = &mut copy {
                    writer.block(id, &bytes, *retained)?;
                }
            }
            if let Some(file) = output {
                file.sync_all()?;
            }
        }
        self.reader.finish()
    }
}

fn lock(path: &Path) -> Result<File> {
    ensure!(!path.is_symlink());
    let mut name = path.file_name().context("missing vault name")?.to_owned();
    name.push(".lock");
    let sidecar = parent(path).join(name);
    if sidecar.try_exists()? {
        ensure!(fs::symlink_metadata(&sidecar)?.is_file());
    }
    ensure!(!sidecar.is_symlink());
    let file = File::options().create(true).truncate(false).write(true)
        .open(sidecar)?;
    file.try_lock()?;
    Ok(file)
}

pub fn create(path: &Path, password: &str, chunked: bool) -> Result<()> {
    let _guard = lock(path)?;
    let keys = Keys::fresh()?;
    let header = keys.wrap(password)?;
    Writer::new(path, chunked, false)?.commit(&header, &encode(&keys, &[])?, password)
}

pub fn list(path: &Path, password: &str) -> Result<Vec<Entry>> {
    Ok(Vault::load(path, password)?.entries)
}

pub fn verify(path: &Path, password: &str) -> Result<()> {
    Vault::load(path, password)?.walk(None, None)
}

pub fn export(path: &Path, password: &str, destination: &Path) -> Result<()> {
    ensure!(!destination.try_exists()?);
    let mut vault = Vault::load(path, password)?;
    ensure!(!parent(destination).canonicalize()?.starts_with(path.canonicalize()?));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(destination)?;
    vault.walk(None, Some(destination))
}

pub fn convert(path: &Path, password: &str, destination: &Path, chunked: bool) -> Result<()> {
    let mut vault = Vault::load(path, password)?;
    ensure!(!parent(destination).canonicalize()?.starts_with(path.canonicalize()?));
    let _guard = lock(destination)?;
    let mut writer = Writer::new(destination, chunked, false)?;
    vault.walk(Some((&mut writer, false)), None)?;
    writer.commit(&vault.header, &vault.manifest, password)?;
    verify(destination, password)
}

pub fn change_password(path: &Path, password: &str, new: &str) -> Result<()> {
    let _guard = lock(path)?;
    let mut vault = Vault::load(path, password)?;
    let header = vault.keys.wrap(new)?;
    let mut writer = Writer::new(path, vault.reader.directory.is_some(), true)?;
    vault.walk(Some((&mut writer, true)), None)?;
    writer.commit(&header, &vault.manifest, new)
}

fn append(vault: &mut Vault, writer: &mut Writer, source: &Path, prefix: &str, depth: usize) -> Result<()> {
    ensure!(depth <= 128);
    let name = source.file_name().and_then(|n| n.to_str()).context("invalid filename")?;
    component(name)?;
    let path = format!("{prefix}{name}");
    ensure!(path.len() <= 4096);
    let meta = fs::symlink_metadata(source)?;
    ensure!(meta.is_file() || meta.is_dir());
    let mut entry = Entry { path, directory: meta.is_dir(), size: 0, blocks: vec![] };
    if meta.is_dir() {
        let next = format!("{}/", entry.path);
        vault.entries.push(entry);
        for child in fs::read_dir(source)? {
            append(vault, writer, &child?.path(), &next, depth + 1)?;
        }
    } else {
        let mut file = regular(source)?;
        entry.size = file.metadata()?.len();
        let mut remaining = entry.size;
        let mut buf = Zeroizing::new(vec![0; remaining.min(BLOCK as u64) as usize]);
        while remaining > 0 {
            let i = entry.blocks.len();
            let n = entry.len_at(i);
            file.read_exact(&mut buf[..n])?;
            let id = new_id()?;
            entry.blocks.push(id.clone());
            let bytes = seal(&vault.keys.content, &entry.aad(&vault.keys, i), &buf[..n])?;
            writer.block(&id, &bytes, false)?;
            remaining -= n as u64;
        }
        ensure!(file.read(&mut [0])? == 0);
        vault.entries.push(entry);
    }
    Ok(())
}

pub fn import(path: &Path, password: &str, source: &Path) -> Result<()> {
    let _guard = lock(path)?;
    let mut vault = Vault::load(path, password)?;
    let src = source.canonicalize()?;
    let dst = path.canonicalize()?;
    ensure!(!dst.starts_with(&src) && !src.starts_with(&dst));
    let mut writer = Writer::new(path, vault.reader.directory.is_some(), true)?;
    vault.walk(Some((&mut writer, true)), None)?;
    append(&mut vault, &mut writer, source, "", 1)?;
    let manifest = encode(&vault.keys, &vault.entries)?;
    writer.commit(&vault.header, &manifest, password)
}
