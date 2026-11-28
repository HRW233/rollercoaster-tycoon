//! Save storage for both targets: files on the desktop, `localStorage` in the
//! browser. Both sit behind [`shared::SaveIo`], so the UI does not care which
//! one it is talking to.

use shared::{SaveError, SaveIo};

/// Boxed backend stored as a Bevy resource.
pub type Backend = Box<dyn SaveIo + Send + Sync>;

#[cfg(not(target_arch = "wasm32"))]
pub fn make_backend() -> Backend {
    Box::new(shared::FileSaveIo::new(shared::FileSaveIo::default_dir()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn backend_description() -> String {
    format!("Files in {}", shared::FileSaveIo::default_dir().display())
}

#[cfg(target_arch = "wasm32")]
pub fn make_backend() -> Backend {
    Box::new(LocalStorageIo)
}

#[cfg(target_arch = "wasm32")]
pub fn backend_description() -> String {
    "Browser storage (localStorage)".to_string()
}

// ------------------------------------------------------------- browser store

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Default)]
pub struct LocalStorageIo;

#[cfg(target_arch = "wasm32")]
impl LocalStorageIo {
    fn storage(&self) -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn key(slot: u8) -> String {
        format!("rct-slot-{slot}")
    }
}

#[cfg(target_arch = "wasm32")]
impl SaveIo for LocalStorageIo {
    fn read(&self, slot: u8) -> Result<Option<Vec<u8>>, SaveError> {
        let Some(store) = self.storage() else {
            return Ok(None);
        };
        match store.get_item(&Self::key(slot)) {
            Ok(Some(text)) => base64_decode(&text)
                .map(Some)
                .ok_or_else(|| SaveError::Corrupt("browser save is not valid base64".into())),
            Ok(None) => Ok(None),
            Err(_) => Err(SaveError::Corrupt(
                "browser storage refused the read".into(),
            )),
        }
    }

    fn write(&mut self, slot: u8, bytes: &[u8]) -> Result<(), SaveError> {
        let Some(store) = self.storage() else {
            return Err(SaveError::Corrupt("browser storage is unavailable".into()));
        };
        store
            .set_item(&Self::key(slot), &base64_encode(bytes))
            .map_err(|_| SaveError::Corrupt("browser storage is full".into()))
    }

    fn delete(&mut self, slot: u8) -> Result<(), SaveError> {
        let Some(store) = self.storage() else {
            return Ok(());
        };
        store
            .remove_item(&Self::key(slot))
            .map_err(|_| SaveError::Corrupt("browser storage refused the delete".into()))
    }
}

// -------------------------------------------------------------------- base64

#[cfg(target_arch = "wasm32")]
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[cfg(target_arch = "wasm32")]
fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for byte in text.bytes() {
        if byte == b'=' {
            break;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'\n' | b'\r' => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}
