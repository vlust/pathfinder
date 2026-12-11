//! The standard library, `@pf`, as the binary carries it.
//!
//! Every file of `std/` is embedded when `pf` is built, so a `pf` copied
//! anywhere loads the `@pf` it was built with, whatever became of the
//! checkout. It is read from a copy unpacked into the cache,
//! `<cache>/std/<digest>` ([`crate::sources::cache_root`]), the way a git
//! library is checked out once: keyed by what it holds, so two builds of
//! `pf` with different standard libraries never share one. The copy is a
//! directory because a file of `@pf` is named like any other, and an editor
//! that follows a name into the standard library opens a file there. Each
//! process compares the copy with what it carries before reading it and
//! unpacks it again if anything differs, so an edit made in the cache never
//! reaches a build.
//!
//! `PF_STD` names a standard-library directory to read instead, and only
//! when it is set does `pf` read `@pf` from anywhere it was not built with:
//! while working on `std/` itself, `PF_STD=pathfinder/std pf watch ...`
//! reads and watches the checkout, and rebuilds on every edit.
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::EvalError;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/std.rs"));
}

/// The variable that names a standard-library directory to read instead of
/// the one the binary carries.
pub const STD_DIR: &str = "PF_STD";

/// The standard-library directory `PF_STD` names, if it is set: a
/// directory read from disk as it is now, which a watcher watches.
pub fn overridden() -> Result<Option<PathBuf>, EvalError> {
    let Some(dir) = std::env::var_os(STD_DIR).filter(|dir| !dir.is_empty()) else {
        return Ok(None);
    };
    let dir = PathBuf::from(dir);
    dir.canonicalize()
        .ok()
        .filter(|dir| dir.is_dir())
        .map(Some)
        .ok_or_else(|| {
            EvalError::new(
                format!("{STD_DIR}={}", dir.display()),
                format!(
                    "not a directory; {STD_DIR} names a standard library to read in place of \
                     the one `pf` carries, such as a checkout's pathfinder/std"
                ),
            )
        })
}

/// The directory `@pf/` names: what `PF_STD` names, or else the binary's own
/// standard library, unpacked.
pub fn root() -> Result<PathBuf, EvalError> {
    match overridden()? {
        Some(dir) => Ok(dir),
        None => unpacked(),
    }
}

/// The binary's standard library on disk, unpacked by the first call in a
/// process and checked against what it carries.
fn unpacked() -> Result<PathBuf, EvalError> {
    static UNPACKED: OnceLock<Result<PathBuf, EvalError>> = OnceLock::new();
    UNPACKED
        .get_or_init(|| {
            let cache = crate::sources::cache_root().join("std");
            let temporary = std::env::temp_dir().join("pathfinder-std");
            let mut refused = vec![];
            for parent in [cache, temporary] {
                let target = parent.join(embedded::DIGEST);
                match unpack(&target) {
                    Ok(()) => return Ok(target.canonicalize().unwrap_or(target)),
                    Err(error) => refused.push(format!("{}: {error}", parent.display())),
                }
            }
            Err(EvalError::new(
                "@pf",
                format!(
                    "cannot unpack the standard library pf carries ({}); set PF_CACHE to a \
                     writable directory",
                    refused.join("; ")
                ),
            ))
        })
        .clone()
}

/// Make `target` hold exactly the embedded files, unless it already does.
fn unpack(target: &Path) -> io::Result<()> {
    if holds_exactly(target) {
        return Ok(());
    }
    let parent = target.parent().unwrap();
    fs::create_dir_all(parent)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temporary = parent.join(format!(
        ".{}.{}.{stamp}",
        embedded::DIGEST,
        std::process::id()
    ));
    let result = (|| {
        for (path, bytes) in embedded::FILES {
            let file = temporary.join(path);
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(&file, bytes)?;
            // The copy is read, never edited: an editor that opens it says so.
            let mut permissions = fs::metadata(&file)?.permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&file, permissions)?;
        }
        if target.exists() {
            fs::remove_dir_all(target)?;
        }
        fs::rename(&temporary, target).or_else(|error| {
            // Another process may have unpacked the same copy meanwhile.
            if holds_exactly(target) {
                Ok(())
            } else {
                Err(error)
            }
        })
    })();
    if temporary.exists() {
        let _ = fs::remove_dir_all(&temporary);
    }
    result
}

/// Whether `dir` holds the embedded files, byte for byte, and nothing else.
fn holds_exactly(dir: &Path) -> bool {
    let mut found = vec![];
    if !list(dir, dir, &mut found) {
        return false;
    }
    found.sort();
    found.len() == embedded::FILES.len()
        && embedded::FILES.iter().all(|(path, bytes)| {
            found.binary_search_by(|f| f.as_str().cmp(path)).is_ok()
                && fs::read(dir.join(path)).is_ok_and(|read| read == *bytes)
        })
}

/// Every file under `dir`, by its path from `root` with `/` between names;
/// false when `dir` cannot be read.
fn list(root: &Path, dir: &Path, found: &mut Vec<String>) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            return false;
        };
        let path = entry.path();
        if path.is_dir() {
            if !list(root, &path, found) {
                return false;
            }
        } else {
            let relative = path.strip_prefix(root).unwrap();
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The binary carries every file of the checkout's `std/`, as it is
    /// now: the build script missed none and none is stale.
    #[test]
    fn the_binary_carries_the_whole_standard_library() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
        let mut found = vec![];
        assert!(list(&source, &source, &mut found));
        found.retain(|path| !path.split('/').any(|name| name.starts_with('.')));
        found.sort();
        let carried: Vec<_> = embedded::FILES.iter().map(|(path, _)| *path).collect();
        assert_eq!(found, carried);
        for (path, bytes) in embedded::FILES {
            assert!(
                fs::read(source.join(path)).unwrap() == *bytes,
                "{path} is stale"
            );
        }
        assert!(carried.contains(&"prelude.star"));
        assert!(carried.contains(&"domains.json"));
        assert!(carried.iter().any(|path| path.starts_with("symbols/")));
    }

    /// A copy changed in the cache, by a file edited, added or removed, is
    /// unpacked again before it is read.
    #[test]
    fn a_changed_copy_is_unpacked_again() {
        let dir = std::env::temp_dir().join(format!("pf-std-unpack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join(embedded::DIGEST);
        unpack(&target).unwrap();
        assert!(holds_exactly(&target));
        let prelude = target.join("prelude.star");
        let mut permissions = fs::metadata(&prelude).unwrap().permissions();
        assert!(permissions.readonly());
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&prelude, permissions).unwrap();
        fs::write(&prelude, "edited").unwrap();
        fs::write(target.join("extra.star"), "X = 1").unwrap();
        assert!(!holds_exactly(&target));
        unpack(&target).unwrap();
        assert!(holds_exactly(&target));
        fs::remove_dir_all(&dir).unwrap();
    }
}
