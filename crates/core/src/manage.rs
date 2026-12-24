use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[cfg(any(target_os = "android", target_os = "linux"))]
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(std::io::Error::from)?;
    Ok(())
}
#[cfg(windows)]
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (a, b) = (wide(from), wide(to));
    // SAFETY: NUL-terminated UTF-16 buffers live for the complete call.
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(a.as_ptr(), b.as_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
fn rename_new(_: &Path, _: &Path) -> Result<()> {
    anyhow::bail!("invalid")
}

pub(super) const TEXT_LIMIT: usize = 1024 * 1024;
pub(super) fn text_path(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "txt" | "md" | "log" | "csv"
        )
    })
}
impl Vault {
    pub(super) fn revision(&self) -> String {
        STANDARD.encode(Sha256::digest(&self.manifest))
    }
    pub(super) fn document(&self, r: &Request, job: &Job) -> Result<Value> {
        let pdf = r.op == "read-pdf";
        let e = self
            .entries
            .iter()
            .find(|e| e.path == r.other && !e.directory)
            .context("invalid")?;
        if pdf {
            ensure!(r.other.to_ascii_lowercase().ends_with(".pdf"), "invalid");
            ensure!(e.size <= 16 * 1024 * 1024, "limit");
        } else {
            ensure!(text_path(&r.other), "invalid");
            ensure!(e.size <= TEXT_LIMIT as u64, "limit");
        }
        let bytes = self.preview_bytes(&r.other, job)?;
        job.check()?;
        if pdf {
            ensure!(bytes.starts_with(b"%PDF-"), "pdfError");
            Ok(json!({"pdf":STANDARD.encode(&bytes[..])}))
        } else {
            let text = std::str::from_utf8(&bytes).context("textError")?;
            ensure!(!text.contains('\0'), "textError");
            Ok(json!({"text":text,"revision":self.revision()}))
        }
    }

    pub(super) fn relocate(&mut self, r: &Request, job: &Job) -> Result<()> {
        ensure!(!self.readonly, "readonly");
        ensure!(r.confirm, "confirm");
        let _source = lock(&self.path)?;
        if r.op == "rename-vault" {
            component(&r.name).context("invalid")?;
            let next = parent(&self.path).join(&r.name);
            ensure!(!next.try_exists()?, "exists");
            let _target = lock(&next)?;
            // Never rename an arbitrary shared folder containing an index.
            if self.chunked {
                for file in fs::read_dir(&self.path)? {
                    let file = file?;
                    let n = file.file_name();
                    let n = n.to_str().context("invalid")?;
                    ensure!(
                        file.file_type()?.is_file()
                            && (n == "index"
                                || (n.len() == 32
                                    && n.bytes().all(|b| b"0123456789abcdef".contains(&b)))),
                        "invalid"
                    );
                }
            }
            self.verify(job)?;
            job.check()?;
            rename_new(&self.path, &next)?;
            self.path = next;
        } else {
            let target = PathBuf::from(&r.other);
            ensure!(
                target.is_absolute() && target.file_name() == self.path.file_name(),
                "invalid"
            );
            self.edit(
                &Request {
                    op: "convert".into(),
                    other: r.other.clone(),
                    chunked: self.chunked,
                    ..Default::default()
                },
                None,
                job,
            )?;
            let _target = lock(&target)?;
            let mut reader = Reader::new(&target)?;
            ensure!(reader.directory.is_some() == self.chunked, "changed");
            check_prefix(&mut reader, &self.header, &self.manifest)?;
            job.plan(self.size() * 3);
            verify_blocks(&mut reader, &self.keys, &self.entries, job)?;
            job.check()?;
            self.path = target;
        }
        Ok(())
    }
}
