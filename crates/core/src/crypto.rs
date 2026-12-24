use anyhow::{anyhow, ensure, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

pub type Key = Zeroizing<[u8; 32]>;
pub const HEADER: usize = 124;
const MAGIC: &[u8] = b"SORO0001";
const PARAMS: [u32; 3] = [65536, 3, 4];

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| anyhow!("OS randomness unavailable"))?;
    Ok(bytes)
}

fn cipher(key: &Key) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new((&**key).into())
}

pub fn seal(key: &Key, aad: &[u8], msg: &[u8]) -> Result<Vec<u8>> {
    let nonce = random::<24>()?;
    let encrypted = cipher(key)
        .encrypt(XNonce::from_slice(&nonce), Payload { msg, aad })
        .map_err(|_| anyhow!("encryption failed"))?;
    Ok([nonce.as_slice(), &encrypted].concat())
}

pub fn open(key: &Key, aad: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(data.len() >= 40);
    cipher(key)
        .decrypt(
            XNonce::from_slice(&data[..24]),
            Payload {
                msg: &data[24..],
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| anyhow!("authentication failed"))
}

fn wrapping(password: &str, prefix: &[u8]) -> Result<Key> {
    ensure!(!password.is_empty() && prefix.len() == 52 && &prefix[..8] == MAGIC);
    let [m, t, p] = PARAMS;
    ensure!(prefix[24..36] == PARAMS.map(u32::to_le_bytes).concat());
    let params = Params::new(m, t, p, Some(32)).map_err(|_| anyhow!("KDF parameters"))?;
    let mut out = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &prefix[36..], &mut out[..])
        .map_err(|_| anyhow!("KDF failed"))?;
    Ok(out)
}

pub struct Keys {
    pub id: [u8; 16],
    master: Key,
    pub directory: Key,
    pub content: Key,
}

impl Keys {
    fn derive(id: [u8; 16], master: Key) -> Self {
        let hk = Hkdf::<Sha256>::new(Some(&id), &master[..]);
        let expand = |label: &[u8]| {
            let mut key = Zeroizing::new([0; 32]);
            hk.expand(label, &mut key[..]).expect("fixed HKDF size");
            key
        };
        Self {
            id,
            master,
            directory: expand(b"directory"),
            content: expand(b"content"),
        }
    }

    pub fn fresh() -> Result<Self> {
        Ok(Self::derive(random()?, Zeroizing::new(random()?)))
    }

    pub fn wrap(&self, password: &str) -> Result<Vec<u8>> {
        ensure!(password.chars().count() >= 12);
        let mut h = MAGIC.to_vec();
        h.extend(self.id);
        h.extend(PARAMS.map(u32::to_le_bytes).concat());
        h.extend(random::<16>()?);
        let wrapped = seal(&wrapping(password, &h)?, &h, &self.master[..])?;
        h.extend(wrapped);
        Ok(h)
    }

    pub fn unlock(h: &[u8], password: &str) -> Result<Self> {
        ensure!(h.len() == HEADER);
        let bytes = open(&wrapping(password, &h[..52])?, &h[..52], &h[52..])?;
        Ok(Self::derive(
            h[8..24].try_into()?,
            Zeroizing::new(bytes[..].try_into()?),
        ))
    }
}

#[test]
fn rfc5869_case_one() {
    let mut out = [0; 42];
    Hkdf::<Sha256>::new(Some(&(0..13).collect::<Vec<u8>>()), &[11; 22])
        .expand(&(240..250).collect::<Vec<u8>>(), &mut out)
        .unwrap();
    assert_eq!(
        hex::encode(out),
        concat!(
            "3cb25f25faacd57a90434f64d0362f2a",
            "2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        )
    );
}

pub const V2: usize = 197;
pub const MAGIC2: &[u8] = b"SORO0002";
const METHODS: [&str; 5] = ["", "password", "key", "and", "or"];

pub fn method(header: &[u8]) -> &'static str {
    if header.len() == HEADER {
        "password"
    } else {
        METHODS[header[52] as usize]
    }
}

fn slot_key(prefix: &[u8], slot: u8, password: &str, file: Option<&Key>) -> Result<Key> {
    let mut out = Zeroizing::new([0; 32]);
    if slot == 1 {
        let file = file.ok_or_else(|| anyhow!("unlock"))?;
        Hkdf::<Sha256>::new(Some(&prefix[36..52]), &file[..])
            .expand(b"sorocrypt-v2-file", &mut out[..])
            .map_err(|_| anyhow!("unlock"))?;
    } else {
        ensure!(!password.is_empty(), "unlock");
        let [m, t, p] = PARAMS;
        let params = Params::new(m, t, p, Some(32)).map_err(|_| anyhow!("unlock"))?;
        let secret: &[u8] = if prefix[52] == 3 {
            &file.ok_or_else(|| anyhow!("unlock"))?[..]
        } else {
            &[]
        };
        Argon2::new_with_secret(secret, Algorithm::Argon2id, Version::V0x13, params)
            .map_err(|_| anyhow!("unlock"))?
            .hash_password_into(password.as_bytes(), &prefix[36..52], &mut out[..])
            .map_err(|_| anyhow!("unlock"))?;
    }
    Ok(out)
}

impl Keys {
    pub fn wrap_v2(&self, method: &str, password: &str, file: Option<&Key>) -> Result<Vec<u8>> {
        let mode = METHODS
            .iter()
            .position(|m| *m == method)
            .ok_or_else(|| anyhow!("invalid"))? as u8;
        ensure!(mode > 0 && (mode != 1) == file.is_some(), "invalid");
        ensure!(
            if mode == 2 {
                password.is_empty()
            } else {
                password.chars().count() >= 12
            },
            "invalid"
        );
        let mut h = MAGIC2.to_vec();
        h.extend(self.id);
        h.extend(PARAMS.map(u32::to_le_bytes).concat());
        h.extend(random::<16>()?);
        h.push(mode);
        for slot in 0..=1 {
            if (slot == 0 && mode == 2) || (slot == 1 && !matches!(mode, 2 | 4)) {
                h.extend([0; 72]);
                continue;
            }
            let mut aad = h[..53].to_vec();
            aad.push(slot);
            let k = slot_key(&h[..53], slot, password, file)?;
            h.extend(seal(&k, &aad, &self.master[..])?);
        }
        // Exercise every enabled opening route before publishing this header.
        for (pw, f) in if mode == 4 {
            vec![(password, None), ("", file)]
        } else {
            vec![(password, file)]
        } {
            let test = Self::access(&h, pw, f)?;
            ensure!(test.master == self.master, "unlock");
        }
        Ok(h)
    }
    pub fn access(h: &[u8], password: &str, file: Option<&Key>) -> Result<Self> {
        if h.len() == HEADER {
            ensure!(file.is_none(), "unlock");
            return Self::unlock(h, password);
        }
        ensure!(
            h.len() == V2
                && &h[..8] == MAGIC2
                && h[24..36] == PARAMS.map(u32::to_le_bytes).concat(),
            "unlock"
        );
        let slot = match (h[52], !password.is_empty(), file.is_some()) {
            (1, true, false) | (3, true, true) if h[125..] == [0; 72] => 0,
            (2, false, true) if h[53..125] == [0; 72] => 1,
            (4, true, false) => 0,
            (4, false, true) => 1,
            _ => anyhow::bail!("unlock"),
        };
        let mut aad = h[..53].to_vec();
        aad.push(slot);
        let k = slot_key(&h[..53], slot, password, file)?;
        let pos = 53 + 72 * slot as usize;
        let master = open(&k, &aad, &h[pos..pos + 72])?;
        Ok(Self::derive(
            h[8..24].try_into()?,
            Zeroizing::new(master[..].try_into()?),
        ))
    }
}

pub fn device_material(header: &[u8], password: &str) -> Result<Key> {
    ensure!(method(header) == "password", "unlock");
    let k = if header.len() == HEADER {
        wrapping(password, &header[..52])?
    } else {
        slot_key(&header[..53], 0, password, None)?
    };
    Keys::device(header, &k)?;
    Ok(k)
}
impl Keys {
    pub fn device(h: &[u8], key: &Key) -> Result<Self> {
        let master = if h.len() == HEADER
            && &h[..8] == MAGIC
            && h[24..36] == PARAMS.map(u32::to_le_bytes).concat()
        {
            open(key, &h[..52], &h[52..])?
        } else {
            ensure!(
                h.len() == V2
                    && &h[..8] == MAGIC2
                    && h[52] == 1
                    && h[125..] == [0; 72]
                    && h[24..36] == PARAMS.map(u32::to_le_bytes).concat(),
                "unlock"
            );
            let mut aad = h[..53].to_vec();
            aad.push(0);
            open(key, &aad, &h[53..125])?
        };
        Ok(Self::derive(
            h[8..24].try_into()?,
            Zeroizing::new(master[..].try_into()?),
        ))
    }
}
