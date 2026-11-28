//! Save file container: metadata plus a versioned, compressed payload.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Bumped whenever the serialised world layout changes incompatibly.
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveMeta {
    pub save_version: u32,
    pub game_version: String,
    pub park_name: String,
    pub seed: u64,
    pub tick: u64,
    pub cash: i64,
    pub guests: usize,
    pub rating: u32,
    /// Set from the host clock when the save is written; cosmetic only, the
    /// simulation never reads a clock.
    pub saved_at: String,
}

impl SaveMeta {
    pub fn describe(&self) -> String {
        format!(
            "{} - {} guests - ${} - rating {}",
            self.park_name, self.guests, self.cash, self.rating
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("save file is from a different version (file {found}, supported {supported})")]
    VersionMismatch { found: u32, supported: u32 },
    #[error("save file is corrupt: {0}")]
    Corrupt(String),
    #[error("compression: {0}")]
    Compression(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Serialise metadata plus the simulation state.
///
/// Layout: `bincode(SaveMeta, T)` compressed with DEFLATE. DEFLATE is used
/// rather than a native codec because the payload must compress identically in
/// the browser and on the desktop. Both parts are versioned through
/// [`SaveMeta::save_version`].
pub fn encode_save<T: Serialize>(meta: &SaveMeta, state: &T) -> Result<Vec<u8>, SaveError> {
    let raw = bincode::serialize(&(meta, state))
        .map_err(|e| SaveError::Corrupt(format!("serialise: {e}")))?;
    Ok(miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9))
}

/// Inverse of [`encode_save`], rejecting saves from another format version.
pub fn decode_save<T: DeserializeOwned>(bytes: &[u8]) -> Result<(SaveMeta, T), SaveError> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(bytes)
        .map_err(|e| SaveError::Compression(format!("{e:?}")))?;
    let (meta, state): (SaveMeta, T) =
        bincode::deserialize(&raw).map_err(|e| SaveError::Corrupt(format!("deserialise: {e}")))?;
    if meta.save_version != SAVE_VERSION {
        return Err(SaveError::VersionMismatch {
            found: meta.save_version,
            supported: SAVE_VERSION,
        });
    }
    Ok((meta, state))
}

/// Cheap integrity check used by the load menu before deserialising the world.
pub fn peek_meta(bytes: &[u8]) -> Option<SaveMeta> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(bytes).ok()?;
    // bincode's self-describing format is not used, so a full decode of the
    // metadata requires knowing T. Instead we re-read through a minimal probe
    // that only needs the leading struct fields.
    let meta: SaveMeta = bincode::deserialize(&raw).ok()?;
    Some(meta)
}
