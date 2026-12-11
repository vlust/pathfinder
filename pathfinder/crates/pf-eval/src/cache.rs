//! What `pf` worked out once and keeps between runs, so the next command
//! that needs it reads it back instead of working it out again: a model's
//! front view.
//!
//! Everything kept is keyed by what it was computed from, never by a name
//! or a time: the bytes of the files it read and the `pf` that computed
//! it ([`Key::new`] mixes in the running binary, so a `pf` built again
//! never reads what another one kept). A changed source is a new key, and
//! a result is never answered from an old one.
//!
//! Entries live under `<cache>/<shelf>/` ([`crate::sources::cache_root`],
//! `PF_CACHE` to move it) and are written whole, by a rename, so two `pf`
//! running at once never read half of one. A cache that cannot be read or
//! written is no error: the result is computed, as with none.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A cache key: the digest of what a result was computed from, and of the
/// binary that computed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key(blake3::Hash);

impl Key {
    /// The key of a result computed from `parts`, in order, by this binary.
    pub fn new(parts: &[&[u8]]) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(binary().as_bytes());
        for part in parts {
            // Each part's length first, so two splits of the same bytes
            // are two keys.
            hasher.update(&(part.len() as u64).to_le_bytes());
            hasher.update(part);
        }
        Self(hasher.finalize())
    }

    pub fn hex(&self) -> String {
        self.0.to_hex().to_string()
    }
}

/// The digest of `bytes`, as a cache keeps what a file held.
pub fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// What identifies the running binary: its path, size and time of writing.
/// A `pf` built again is another binary, and keeps its own results.
fn binary() -> &'static str {
    static BINARY: OnceLock<String> = OnceLock::new();
    BINARY.get_or_init(|| {
        let exe = std::env::current_exe().ok();
        let meta = exe.as_ref().and_then(|exe| std::fs::metadata(exe).ok());
        format!(
            "{} {:?} {:?} {}",
            env!("CARGO_PKG_VERSION"),
            exe,
            meta.as_ref().and_then(|m| m.modified().ok()),
            meta.as_ref().map_or(0, |m| m.len()),
        )
    })
}

/// Whether `PF_CACHE=off` turns the cache off: every result computed, as
/// on a machine that never ran `pf`.
fn off() -> bool {
    std::env::var_os("PF_CACHE").is_some_and(|v| v == "off")
}

fn file(root: &Path, shelf: &str, key: &Key) -> PathBuf {
    let hex = key.hex();
    root.join(shelf).join(&hex[..2]).join(&hex[2..])
}

/// What `shelf` keeps under `key`, if it keeps anything.
pub fn get(shelf: &str, key: &Key) -> Option<Vec<u8>> {
    if off() {
        return None;
    }
    get_in(&crate::sources::cache_root(), shelf, key)
}

fn get_in(root: &Path, shelf: &str, key: &Key) -> Option<Vec<u8>> {
    std::fs::read(file(root, shelf, key)).ok()
}

/// Keep `bytes` under `key` on `shelf`, written whole or not at all.
pub fn put(shelf: &str, key: &Key, bytes: &[u8]) {
    if off() {
        return;
    }
    put_in(&crate::sources::cache_root(), shelf, key, bytes)
}

fn put_in(root: &Path, shelf: &str, key: &Key, bytes: &[u8]) {
    let path = file(root, shelf, key);
    let Some(dir) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let temporary = dir.join(format!(
        ".{}.{}.{:?}",
        key.hex(),
        std::process::id(),
        std::thread::current().id()
    ));
    if std::fs::write(&temporary, bytes).is_ok() && std::fs::rename(&temporary, &path).is_ok() {
        return;
    }
    let _ = std::fs::remove_file(&temporary);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pf-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_kept_result_is_found_by_its_key_only() {
        let dir = scratch("shelf");
        let key = Key::new(&[b"model bytes", b"front"]);
        assert_eq!(get_in(&dir, "test", &key), None);
        put_in(&dir, "test", &key, b"kept");
        assert_eq!(get_in(&dir, "test", &key).as_deref(), Some(&b"kept"[..]));
        // Split differently, the same bytes are another key.
        assert_eq!(
            get_in(&dir, "test", &Key::new(&[b"model bytesfront"])),
            None
        );
        assert_eq!(
            get_in(&dir, "test", &Key::new(&[b"model bytes", b"back"])),
            None
        );
    }
}
