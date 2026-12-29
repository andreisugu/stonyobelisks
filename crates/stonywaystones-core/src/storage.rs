//! Atomic JSON persistence for `StoreSnapshot`.

use std::fs;
use std::path::Path;

use crate::error::{Error, Result};
use crate::model::{SCHEMA_VERSION, StoreSnapshot};

/// Loads a `StoreSnapshot` from `path`, returning an empty default store if the file does not exist.
pub fn load_snapshot(path: &Path) -> Result<StoreSnapshot> {
    if !path.exists() {
        return Ok(StoreSnapshot::default());
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| Error::Storage(format!("failed to read waystones store: {e}")))?;
    let snapshot: StoreSnapshot = serde_json::from_str(&raw)
        .map_err(|e| Error::Storage(format!("failed to parse waystones store JSON: {e}")))?;
    if snapshot.schema_version == 0 || snapshot.schema_version > SCHEMA_VERSION {
        return Err(Error::Storage(format!(
            "unsupported store schema_version {} (supported: 1..={SCHEMA_VERSION})",
            snapshot.schema_version
        )));
    }
    Ok(snapshot)
}

/// Persists `snapshot` atomically via a sibling temporary file + rename so crashes never corrupt data.
pub fn save_snapshot(path: &Path, snapshot: &StoreSnapshot) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| Error::Storage(format!("failed to create data directory: {e}")))?;
    }
    let encoded = serde_json::to_string_pretty(snapshot)
        .map_err(|e| Error::Storage(format!("failed to serialize store: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, encoded)
        .map_err(|e| Error::Storage(format!("failed to write temporary store file: {e}")))?;
    fs::rename(&tmp, path)
        .map_err(|e| Error::Storage(format!("failed to commit store file: {e}")))?;
    Ok(())
}
