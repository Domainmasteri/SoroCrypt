use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use serde_json::{json, Value};
use std::io::{Cursor, Seek, SeekFrom};

impl Vault {
    pub(super) fn preview_bytes(&self, path: &str, job: &Job) -> Result<Zeroizing<Vec<u8>>> {
        let mut reader = self.reader()?;
        let mut offset = 0u64;
        for entry in &self.entries {
            if entry.path != path {
                offset += entry.size + 40 * entry.blocks.len() as u64;
                continue;
            }
            ensure!(
                !entry.directory && entry.size <= 24 * 1024 * 1024,
                "previewError"
            );
            if !self.chunked {
                reader.stream.seek(SeekFrom::Current(offset.try_into()?))?;
            }
            let mut data = Zeroizing::new(Vec::with_capacity(entry.size as usize));
            for (i, id) in entry.blocks.iter().enumerate() {
                job.check()?;
                let bytes = reader.block(id, entry.len_at(i) + 40)?;
                data.extend_from_slice(&open(
                    &self.keys.content,
                    &entry.aad(&self.keys, i),
                    &bytes,
                )?);
            }
            return Ok(data);
        }
        anyhow::bail!("invalid")
    }
}
pub(super) fn render(data: &[u8], path: &str, small: bool, job: &Job) -> Result<Value> {
    job.check()?;
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "txt" | "md" | "log" | "csv") {
        let text = std::str::from_utf8(data).context("previewError")?;
        return Ok(json!({"text":text.chars().take(if small{160}else{65536}).collect::<String>()}));
    }
    let format = image::guess_format(data).context("previewError")?;
    ensure!(
        matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        ),
        "previewError"
    );
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(80 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().context("previewError")?;
    let (w, h) = decoder.dimensions();
    ensure!(
        u64::from(w) * u64::from(h) <= 20_000_000 && decoder.total_bytes() <= 80 * 1024 * 1024,
        "previewError"
    );
    let orientation = decoder.orientation().ok();
    job.check()?;
    let image = DynamicImage::from_decoder(decoder).context("previewError")?;
    job.check()?;
    let bound = if small { 256 } else { 1600 };
    let mut result = image.thumbnail(bound, bound);
    drop(image);
    if let Some(o) = orientation {
        result.apply_orientation(o);
    }
    let mut out = Cursor::new(Vec::new());
    result.write_to(&mut out, ImageFormat::Png)?;
    job.check()?;
    Ok(json!({"png":STANDARD.encode(out.into_inner())}))
}
