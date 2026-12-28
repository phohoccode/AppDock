//! CWD-independent platform paths, crash-safe atomic file writes, and bounded JSON readers.
//!
//! Platform path resolution and Windows-safe `atomic_write_file` are selectively adapted
//! from iDock (`crates/idock-core/src/platform_paths.rs`, MIT OR Apache-2.0).

use crate::error::{StoreError, StoreResult};
use serde::de::DeserializeOwned;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Hard cap (16 MiB) for untrusted JSON files read into memory (profiles, catalogs, exports).
pub const MAX_JSON_IMPORT_BYTES: u64 = 16 * 1024 * 1024;

/// Resolves the canonical per-user AppDock data directory (`%LOCALAPPDATA%\AppDock` on Windows,
/// `$XDG_DATA_HOME/appdock` or `~/.local/share/appdock` on Linux, `~/Library/Application Support/AppDock` on macOS).
pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = non_empty_env("LOCALAPPDATA") {
            return PathBuf::from(local).join("AppDock");
        }
        if let Some(profile) = non_empty_env("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("AppDock");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = non_empty_env("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("AppDock");
        }
    }

    if let Some(xdg) = non_empty_env("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("appdock");
    }
    if let Some(home) = non_empty_env("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("appdock");
    }
    std::env::temp_dir().join("AppDock")
}

/// Resolves the AppDock cache directory (icons, downloaded catalog caches).
pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        app_data_dir().join("cache")
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = non_empty_env("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Caches")
                .join("AppDock");
        }
        app_data_dir().join("cache")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = non_empty_env("XDG_CACHE_HOME") {
            return PathBuf::from(xdg).join("appdock");
        }
        if let Some(home) = non_empty_env("HOME") {
            return PathBuf::from(home).join(".cache").join("appdock");
        }
        app_data_dir().join("cache")
    }
}

pub fn icons_cache_dir() -> PathBuf {
    cache_dir().join("icons")
}

pub fn default_db_path() -> PathBuf {
    app_data_dir().join("appdock.db")
}

/// Atomically writes `data` to `path` via a sibling temp file + `sync_all` + rename,
/// with Windows-safe backup/swap fallback when replacing an existing destination.
pub fn atomic_write_file(path: &Path, data: &[u8]) -> StoreResult<()> {
    let parent = path.parent().ok_or_else(|| {
        StoreError::InvalidState(format!(
            "atomic_write_file requires a path with a parent directory: '{}'",
            path.display()
        ))
    })?;
    std::fs::create_dir_all(parent).map_err(|source| StoreError::Io {
        context: format!("create directory '{}'", parent.display()),
        source,
    })?;

    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("appdock.dat");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{nanos}"));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp_path)?;
        f.write_all(data)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(source) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(StoreError::Io {
            context: format!("write temp file '{}'", tmp_path.display()),
            source,
        });
    }

    match std::fs::rename(&tmp_path, path) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            #[cfg(target_os = "windows")]
            {
                if path.exists() {
                    let backup = parent.join(format!(".{file_name}.bak.{pid}.{nanos}"));
                    if std::fs::rename(path, &backup).is_ok() {
                        match std::fs::rename(&tmp_path, path) {
                            Ok(()) => {
                                let _ = std::fs::remove_file(&backup);
                                return Ok(());
                            }
                            Err(e2) => {
                                let _ = std::fs::rename(&backup, path);
                                let _ = std::fs::remove_file(&tmp_path);
                                return Err(StoreError::Io {
                                    context: format!("atomic swap '{}'", path.display()),
                                    source: e2,
                                });
                            }
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp_path);
            Err(StoreError::Io {
                context: format!("rename '{}' -> '{}'", tmp_path.display(), path.display()),
                source: rename_err,
            })
        }
    }
}

/// Reads and deserializes a JSON file after enforcing `max_bytes` so untrusted
/// files cannot cause unbounded memory allocation.
pub fn read_bounded_json<T: DeserializeOwned>(path: &Path, max_bytes: u64) -> StoreResult<T> {
    let meta = std::fs::metadata(path).map_err(|source| StoreError::Io {
        context: format!("stat JSON file '{}'", path.display()),
        source,
    })?;
    if meta.len() > max_bytes {
        return Err(StoreError::FileTooLarge {
            path: path.display().to_string(),
            limit_bytes: max_bytes,
            actual_bytes: meta.len(),
        });
    }
    let bytes = std::fs::read(path).map_err(|source| StoreError::Io {
        context: format!("read JSON file '{}'", path.display()),
        source,
    })?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn non_empty_env(key: &str) -> Option<OsString> {
    std::env::var_os(key).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_overwrites_cleanly_and_bounded_json_rejects_oversized() {
        let dir = tempfile::tempdir().ok();
        assert!(dir.is_some());
        if let Some(dir) = dir {
            let p = dir.path().join("cfg.json");
            assert!(atomic_write_file(&p, br#"{"ok":true}"#).is_ok());
            assert!(atomic_write_file(&p, br#"{"ok":false}"#).is_ok());
            let parsed: serde_json::Value =
                read_bounded_json(&p, 1024).unwrap_or(serde_json::Value::Null);
            assert_eq!(parsed["ok"], serde_json::Value::Bool(false));

            let too_big = read_bounded_json::<serde_json::Value>(&p, 4);
            assert!(matches!(too_big, Err(StoreError::FileTooLarge { .. })));
        }
    }

    #[test]
    fn platform_paths_are_absolute() {
        assert!(app_data_dir().is_absolute());
        assert!(cache_dir().is_absolute());
        assert!(default_db_path().is_absolute());
    }
}
