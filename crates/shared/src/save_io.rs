//! Storage abstraction so native builds write files and the browser writes
//! `localStorage`, behind one trait.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::save::{decode_save, SaveError};

/// Save slots: 0 is the autosave, 1..=3 are manual slots.
pub const SLOT_AUTOSAVE: u8 = 0;
pub const SLOT_COUNT: u8 = 4;

pub trait SaveIo {
    /// Read a slot's bytes, `None` when the slot is empty.
    fn read(&self, slot: u8) -> Result<Option<Vec<u8>>, SaveError>;
    fn write(&mut self, slot: u8, bytes: &[u8]) -> Result<(), SaveError>;
    fn delete(&mut self, slot: u8) -> Result<(), SaveError>;
    /// Slot numbers that currently hold a save.
    fn occupied(&self) -> Vec<u8> {
        (0..SLOT_COUNT)
            .filter(|s| matches!(self.read(*s), Ok(Some(_))))
            .collect()
    }
}

/// Native storage: one file per slot under a platform data directory.
pub struct FileSaveIo {
    dir: PathBuf,
}

impl FileSaveIo {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Platform data directory for the game, created on demand at write time.
    pub fn default_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("RCT_SAVE_DIR") {
            return PathBuf::from(dir);
        }
        let base = if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            PathBuf::from(xdg)
        } else if cfg!(target_os = "windows") {
            std::env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."))
        } else if cfg!(target_os = "macos") {
            std::env::var("HOME")
                .map(|h| Path::new(&h).join("Library/Application Support"))
                .unwrap_or_else(|_| PathBuf::from("."))
        } else {
            std::env::var("HOME")
                .map(|h| Path::new(&h).join(".local/share"))
                .unwrap_or_else(|_| PathBuf::from("."))
        };
        base.join("rollercoaster-tycoon/saves")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, slot: u8) -> PathBuf {
        self.dir.join(format!("slot{slot}.rct"))
    }
}

impl SaveIo for FileSaveIo {
    fn read(&self, slot: u8) -> Result<Option<Vec<u8>>, SaveError> {
        match std::fs::read(self.path(slot)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(SaveError::Io(e)),
        }
    }

    fn write(&mut self, slot: u8, bytes: &[u8]) -> Result<(), SaveError> {
        std::fs::create_dir_all(&self.dir)?;
        // Write to a temporary file then rename, so a crash cannot truncate an
        // existing save.
        let tmp = self.dir.join(format!("slot{slot}.tmp"));
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, self.path(slot))?;
        Ok(())
    }

    fn delete(&mut self, slot: u8) -> Result<(), SaveError> {
        match std::fs::remove_file(self.path(slot)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(SaveError::Io(e)),
        }
    }
}

/// In-memory storage used by tests and the headless harness.
#[derive(Default, Clone)]
pub struct MemorySaveIo {
    slots: Vec<Option<Vec<u8>>>,
}

impl MemorySaveIo {
    pub fn new() -> Self {
        Self {
            slots: vec![None; SLOT_COUNT as usize],
        }
    }
}

impl SaveIo for MemorySaveIo {
    fn read(&self, slot: u8) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.slots.get(slot as usize).cloned().flatten())
    }

    fn write(&mut self, slot: u8, bytes: &[u8]) -> Result<(), SaveError> {
        if let Some(cell) = self.slots.get_mut(slot as usize) {
            *cell = Some(bytes.to_vec());
            Ok(())
        } else {
            Err(SaveError::Corrupt(format!("slot {slot} out of range")))
        }
    }

    fn delete(&mut self, slot: u8) -> Result<(), SaveError> {
        if let Some(cell) = self.slots.get_mut(slot as usize) {
            *cell = None;
        }
        Ok(())
    }
}

/// Round-trip helper used by the load menu: decode and surface a readable error.
pub fn load_from_slot<T: serde::de::DeserializeOwned>(
    io: &impl SaveIo,
    slot: u8,
) -> Result<Option<(crate::SaveMeta, T)>, SaveError> {
    match io.read(slot)? {
        Some(bytes) => decode_save::<T>(&bytes).map(Some),
        None => Ok(None),
    }
}
