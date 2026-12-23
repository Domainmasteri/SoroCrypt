use crate::crypto::{random, Keys};
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const BLOCK: usize = 4 * 1024 * 1024;
pub const MAX_INDEX: usize = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub directory: bool,
    pub size: u64,
    pub blocks: Vec<String>,
}

pub fn new_id() -> Result<String> {
    Ok(format!("{:032x}", u128::from_be_bytes(random()?)))
}

pub fn component(name: &str) -> Result<()> {
    ensure!(!name.is_empty() && name.len() <= 255 && !name.ends_with(['.', ' ']));
    ensure!(!name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']));
    ensure!(!name.chars().any(char::is_control));
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    match base.as_str() {
        "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$" => bail!("device name"),
        _ => {
            for stem in ["COM", "LPT"] {
                if let Some(n) = base.strip_prefix(stem) {
                    ensure!(n.chars().count() != 1 || !"0123456789¹²³".contains(n));
                }
            }
        }
    }
    Ok(())
}

pub fn validate(entries: &[Entry]) -> Result<()> {
    let mut names = HashSet::new();
    let mut directories = HashSet::new();
    let mut ids = HashSet::new();
    for e in entries {
        ensure!(e.path.len() <= 4096 && e.path.split('/').count() <= 128);
        for part in e.path.split('/') {
            component(part)?;
        }
        if let Some((parent, _)) = e.path.rsplit_once('/') {
            ensure!(directories.contains(parent));
        }
        ensure!(names.insert(e.path.to_lowercase()));
        if e.directory {
            ensure!(e.size == 0);
            directories.insert(e.path.as_str());
        }
        ensure!(e.blocks.len() as u64 == e.size.div_ceil(BLOCK as u64));
        for id in &e.blocks {
            ensure!(id.len() == 32 && id.bytes().all(|c| b"0123456789abcdef".contains(&c)));
            ensure!(ids.insert(id));
        }
    }
    Ok(())
}

impl Entry {
    pub fn len_at(&self, index: usize) -> usize {
        (self.size - index as u64 * BLOCK as u64).min(BLOCK as u64) as usize
    }

    pub fn aad(&self, keys: &Keys, index: usize) -> Vec<u8> {
        let mut bytes = keys.id.to_vec();
        bytes.extend(self.size.to_le_bytes());
        bytes.extend((index as u64).to_le_bytes());
        bytes.extend(self.blocks[index].as_bytes());
        bytes.extend(self.path.as_bytes());
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn unsafe_names() {
        for name in [
            "", ".", "..", "a/b", "C:", "x\\y", "CON.txt", "a.", "lpt²", "x ",
        ] {
            assert!(component(name).is_err());
        }
    }

    proptest! {
        #[test]
        fn rejects_separators(a in ".*", b in ".*") {
            for sep in ['/', '\\', ':'] {
                let name = format!("{a}{sep}{b}");
                prop_assert!(component(&name).is_err());
            }
        }
    }
}
