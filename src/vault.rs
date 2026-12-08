//! Encrypted credential storage (AES-256-GCM). The key comes from FERRO_ENCRYPTION_KEY
//! (base64, 32 bytes) or is generated once into `<db>.key` next to the database.

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::RngCore;
use serde_json::Value;

pub struct Vault {
    cipher: Aes256Gcm,
}

impl Vault {
    pub fn load(db_path: &str) -> Result<Self> {
        let key: Vec<u8> = if let Ok(k) = std::env::var("FERRO_ENCRYPTION_KEY") {
            B64.decode(k.trim()).map_err(|_| anyhow!("FERRO_ENCRYPTION_KEY must be base64"))?
        } else {
            let path = format!("{}.key", db_path);
            match std::fs::read_to_string(&path) {
                Ok(s) => B64.decode(s.trim())?,
                Err(_) => {
                    let mut k = vec![0u8; 32];
                    rand::thread_rng().fill_bytes(&mut k);
                    std::fs::write(&path, B64.encode(&k))?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
                    }
                    tracing::info!("generated encryption key at {} — back it up", path);
                    k
                }
            }
        };
        if key.len() != 32 {
            return Err(anyhow!("encryption key must be 32 bytes"));
        }
        Ok(Self { cipher: Aes256Gcm::new_from_slice(&key).map_err(|e| anyhow!("{e}"))? })
    }

    pub fn encrypt(&self, v: &Value) -> Result<String> {
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce);
        let ct = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce), v.to_string().as_bytes())
            .map_err(|_| anyhow!("encryption failed"))?;
        let mut out = nonce.to_vec();
        out.extend(ct);
        Ok(B64.encode(out))
    }

    pub fn decrypt(&self, s: &str) -> Result<Value> {
        let raw = B64.decode(s)?;
        if raw.len() < 13 {
            return Err(anyhow!("corrupt credential"));
        }
        let (nonce, ct) = raw.split_at(12);
        let pt = self
            .cipher
            .decrypt(Nonce::from_slice(nonce), ct)
            .map_err(|_| anyhow!("cannot decrypt credential (wrong encryption key?)"))?;
        Ok(serde_json::from_slice(&pt)?)
    }
}
