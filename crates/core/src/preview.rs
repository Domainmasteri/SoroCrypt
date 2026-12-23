use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageFormat, ImageReader, Limits};
use serde_json::{json, Value};
use std::io::{Cursor, Seek, SeekFrom};

impl Vault {
    pub(super) fn preview(&self, path: &str, job: &Job) -> Result<Value> {
        let mut reader = self.reader()?;
        let mut offset = 0u64;
        for entry in &self.entries {
            if entry.path != path {
                offset += entry.size + 40 * entry.blocks.len() as u64;
                continue;
            }
            ensure!(
                !entry.directory && entry.size <= BLOCK as u64,
                "previewError"
            );
            if !self.chunked {
                reader.stream.seek(SeekFrom::Current(offset.try_into()?))?;
            }
            job.check()?;
            let data = if entry.size == 0 {
                Zeroizing::new(Vec::new())
            } else {
                let bytes = reader.block(&entry.blocks[0], entry.size as usize + 40)?;
                open(&self.keys.content, &entry.aad(&self.keys, 0), &bytes)?
            };
            let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "txt" | "md" | "log" | "csv") {
                let text = std::str::from_utf8(&data).context("previewError")?;
                return Ok(json!({"text":text.chars().take(2048).collect::<String>()}));
            }
            let format = image::guess_format(&data).context("previewError")?;
            ensure!(
                matches!(
                    format,
                    ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
                ),
                "previewError"
            );
            let mut decoder = ImageReader::with_format(Cursor::new(&data[..]), format);
            let mut limits = Limits::default();
            limits.max_image_width = Some(3072);
            limits.max_image_height = Some(3072);
            limits.max_alloc = Some(48 * 1024 * 1024);
            decoder.limits(limits);
            let thumb = decoder
                .decode()
                .context("previewError")?
                .thumbnail(256, 192);
            job.check()?;
            let mut out = Cursor::new(Vec::new());
            thumb.write_to(&mut out, ImageFormat::Png)?;
            return Ok(json!({"png":STANDARD.encode(out.into_inner())}));
        }
        anyhow::bail!("invalid")
    }
}
