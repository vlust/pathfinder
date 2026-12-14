//! What `pf` worked out once and keeps between runs, so the next command
//! that needs it reads it back instead of working it out again: a model's
//! front view, the catalogue of a project's libraries.
//!
//! Everything kept is keyed by what it was computed from, never by a name
//! or a time: the bytes of the files it read and the `pf` that computed
//! it ([`Key::new`] mixes in the running binary, so a `pf` built again
//! never reads what another one kept). A changed source is a new key, and
//! a result is never answered from an old one.
//!
//! A result whose inputs are not known up front, such as a catalogue that
//! reads whatever files its libraries load, is computed while
//! [`recording`]: every file the evaluator reads, every file it looks for
//! and every directory it lists goes through this module's [`read`],
//! [`is_file`] and [`list`], and is noted with what it held. The result is
//! kept with those [`Reads`], and is good only while [`Reads::hold`].
//!
//! Entries live under `<cache>/<shelf>/` ([`crate::sources::cache_root`],
//! `PF_CACHE` to move it) and are written whole, by a rename, so two `pf`
//! running at once never read half of one. A cache that cannot be read or
//! written is no error: the result is computed, as with none. What no run
//! has read for a month goes ([`prune`]).
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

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
    let path = file(root, shelf, key);
    let bytes = std::fs::read(&path).ok()?;
    // Used now: kept as long as it is used ([`prune`]).
    let _ = std::fs::File::options()
        .write(true)
        .open(&path)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(bytes)
}

/// How long an entry no run has used is kept. A `pf` built again keeps
/// its own results under new keys, so what an older one kept is used no
/// more, and goes after this long.
const UNUSED: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 60 * 60);
/// How often a shelf is looked over for what is no longer used.
const PRUNED: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Remove what `shelf` keeps that no run has used for [`UNUSED`], at most
/// once each [`PRUNED`]: a cache that only grew would fill the disk with
/// the results of every `pf` ever built.
fn prune(root: &Path, shelf: &str, now: std::time::SystemTime) {
    let shelf = root.join(shelf);
    let marker = shelf.join(".pruned");
    let since = |path: &Path| {
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
        now.duration_since(modified).ok()
    };
    if since(&marker).is_some_and(|since| since < PRUNED) {
        return;
    }
    if std::fs::write(&marker, b"").is_err() {
        return;
    }
    for bucket in entries(&shelf).unwrap_or_default() {
        for entry in entries(&bucket).unwrap_or_default() {
            if since(&entry).is_some_and(|since| since > UNUSED) {
                let _ = std::fs::remove_file(&entry);
            }
        }
    }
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
        prune(root, shelf, std::time::SystemTime::now());
        return;
    }
    let _ = std::fs::remove_file(&temporary);
}

/// What one look at the disk found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Seen {
    /// A file read, by the digest of its bytes, or none where it could not
    /// be read.
    Bytes(Option<String>),
    /// The relative age of a generated model and its source is a build input.
    Modified(Option<std::time::SystemTime>),
    /// What a path is: `file`, `dir`, or `none`.
    Is(String),
    /// A module path can still exist after a symlink points elsewhere.
    Resolved(Option<PathBuf>),
    /// A directory's entries, by name, sorted; none where it could not be
    /// listed.
    Listing(Option<Vec<String>>),
    /// Catalogue discovery depends on sheet paths and attachment names.
    Catalogue(Vec<PathBuf>),
}

/// Every look at the disk a computation took, and what each found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reads(BTreeMap<String, Seen>);

impl Reads {
    /// Whether the disk still holds what it held for each read: a file
    /// with the same bytes, the same kind of path, a directory with the
    /// same entries.
    pub fn hold(&self) -> bool {
        self.0.iter().all(|(entry, seen)| {
            let (_, path) = entry.split_once(' ').unwrap_or_default();
            look(path.as_ref(), seen) == *seen
        })
    }

    /// Carry a cache hit or a worker's dependencies into the caller's recording.
    pub fn include(&self) {
        RECORDING.with_borrow_mut(|open| {
            for reads in open {
                reads.0.extend(self.0.clone());
            }
        });
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Look at `path` again the way `seen` looked at it.
fn look(path: &Path, seen: &Seen) -> Seen {
    match seen {
        Seen::Modified(_) => {
            Seen::Modified(std::fs::metadata(path).and_then(|m| m.modified()).ok())
        }
        Seen::Bytes(_) => Seen::Bytes(std::fs::read(path).ok().map(|b| digest(&b))),
        Seen::Is(_) => Seen::Is(kind(path).to_owned()),
        Seen::Resolved(_) => Seen::Resolved(path.canonicalize().ok()),
        Seen::Catalogue(_) => Seen::Catalogue(catalogue_paths(path)),
        Seen::Listing(_) => listing(&entries(path)),
    }
}

fn kind(path: &Path) -> &'static str {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => "file",
        Ok(meta) if meta.is_dir() => "dir",
        _ => "none",
    }
}

fn entries(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect()
}

thread_local! {
    /// The recordings open on this thread, innermost last: every look at
    /// the disk is noted in each. The evaluator looks at the disk on the
    /// thread it runs on alone (see the tests), so a recording holds what
    /// its computation read, no more and no less, however many threads
    /// evaluate at once.
    static RECORDING: std::cell::RefCell<Vec<Reads>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn note(path: &Path, seen: Seen) {
    RECORDING.with_borrow_mut(|open| {
        if open.is_empty() {
            return;
        }
        let tag = match seen {
            Seen::Bytes(_) => "bytes",
            Seen::Modified(_) => "modified",
            Seen::Is(_) => "is",
            Seen::Resolved(_) => "resolved",
            Seen::Listing(_) => "listing",
            Seen::Catalogue(_) => "sheets",
        };
        let entry = format!("{tag} {}", path.display());
        for reads in open.iter_mut() {
            reads.0.insert(entry.clone(), seen.clone());
        }
    })
}

/// Run `compute`, and note every file it reads, every path it looks for
/// and every directory it lists through this module.
pub fn recording<T>(compute: impl FnOnce() -> T) -> (T, Reads) {
    RECORDING.with_borrow_mut(|open| open.push(Reads::default()));
    let result = compute();
    let reads = RECORDING
        .with_borrow_mut(|open| open.pop())
        .expect("opened above");
    (result, reads)
}

pub(crate) fn resolve(path: &Path) -> io::Result<PathBuf> {
    let resolved = path.canonicalize();
    note(path, Seen::Resolved(resolved.as_ref().ok().cloned()));
    resolved
}

/// Record a timestamp only when the build itself compares file ages.
pub fn modified(path: &Path) -> Option<std::time::SystemTime> {
    let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    note(path, Seen::Modified(time));
    time
}

/// Read a file's bytes, noted where a recording is open.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    read_hashed(path.as_ref()).map(|(bytes, _)| bytes)
}

/// A model's own cache and the enclosing build use the same content digest.
pub fn read_hashed(path: &Path) -> io::Result<(Vec<u8>, String)> {
    let read = std::fs::read(path).map(|bytes| {
        let hash = digest(&bytes);
        (bytes, hash)
    });
    note(
        path,
        Seen::Bytes(read.as_ref().ok().map(|(_, hash)| hash.clone())),
    );
    read
}

/// Read a file as text, noted where a recording is open.
pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })
}

/// Whether `path` is a file, noted where a recording is open.
pub fn is_file(path: impl AsRef<Path>) -> bool {
    looked_at(path.as_ref()) == "file"
}

/// Whether `path` is a directory, noted where a recording is open.
pub fn is_dir(path: impl AsRef<Path>) -> bool {
    looked_at(path.as_ref()) == "dir"
}

/// What `path` is, `file`, `dir` or `none`, noted where a recording is
/// open: a path looked for before it is read, such as one a `load()`
/// resolves, so that a file made where none was is seen.
pub fn looked_at(path: &Path) -> &'static str {
    let found = kind(path);
    note(path, Seen::Is(found.to_owned()));
    found
}

/// Record a single dependency for the search, including new files in
/// previously empty subdirectories. Individual reads still hash the bytes.
pub(crate) fn sheets(root: &Path) -> Vec<PathBuf> {
    let mut found = catalogue_paths(root);
    note(root, Seen::Catalogue(found.clone()));
    found.retain(|p| p.extension().is_some_and(|ext| ext == "star"));
    found
}

fn catalogue_paths(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    let mut pending = vec![(root.to_owned(), false)];
    while let Some((dir, pictures)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if dir == root
                && [crate::catalogue::TESTS, "out", ".git"]
                    .iter()
                    .any(|name| entry.file_name() == *name)
            {
                continue;
            }
            // DirEntry usually has the kind already. Follow directory links
            // as in catalogue discovery, without statting every asset.
            let directory = match entry.file_type() {
                Ok(kind) if !kind.is_symlink() => kind.is_dir(),
                _ => entry.path().is_dir(),
            };
            if directory {
                pending.push((entry.path(), pictures || entry.file_name() == "pictures"));
            } else if pictures
                || Path::new(&entry.file_name())
                    .extension()
                    .is_some_and(|ext| ext == "star")
            {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    found
}

/// The paths in a directory, in no order, noted where a recording is open.
pub fn list(dir: impl AsRef<Path>) -> io::Result<Vec<PathBuf>> {
    let dir = dir.as_ref();
    let found = entries(dir);
    // Noted as `hold` lists it again: the names, sorted.
    note(dir, listing(&found));
    found
}

fn listing(found: &io::Result<Vec<PathBuf>>) -> Seen {
    let names = found.as_ref().ok().map(|paths| {
        let mut names: Vec<_> = paths
            .iter()
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect();
        names.sort();
        names
    });
    Seen::Listing(names)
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
    fn reads_hold_until_what_they_read_changes() {
        let dir = scratch("reads");
        let file = dir.join("a.star");
        std::fs::write(&file, "A = 1\n").unwrap();
        let ((), reads) = recording(|| {
            read_to_string(&file).unwrap();
            assert!(!is_file(dir.join("b.star")));
            list(&dir).unwrap();
        });
        assert_eq!(reads.len(), 3);
        assert!(reads.hold());
        // The same bytes written again change nothing.
        std::fs::write(&file, "A = 1\n").unwrap();
        assert!(reads.hold());
        std::fs::write(&file, "A = 2\n").unwrap();
        assert!(!reads.hold(), "a file read holds other bytes");
        std::fs::write(&file, "A = 1\n").unwrap();
        std::fs::write(dir.join("b.star"), "").unwrap();
        assert!(!reads.hold(), "a file looked for and not found is there");
        std::fs::remove_file(dir.join("b.star")).unwrap();
        assert!(reads.hold());
        std::fs::write(dir.join("c.star"), "").unwrap();
        assert!(!reads.hold(), "a directory listed has another entry");
    }

    #[test]
    fn discovery_tracks_new_sheets_and_picture_names_but_skips_output_and_unrelated_assets() {
        let dir = scratch("discovery");
        let nested = dir.join("parts/one");
        std::fs::create_dir_all(&nested).unwrap();
        let (_, reads) = recording(|| sheets(&dir));
        std::fs::write(nested.join("model.step"), "").unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        std::fs::write(dir.join("out/result.star"), "").unwrap();
        assert!(reads.hold());
        let sheet = nested.join("new.star");
        std::fs::write(&sheet, "").unwrap();
        assert!(!reads.hold());
        let (found, reads) = recording(|| sheets(&dir));
        assert_eq!(found, [sheet]);
        std::fs::create_dir(nested.join("pictures")).unwrap();
        std::fs::write(nested.join("pictures/front.png"), "image").unwrap();
        assert!(!reads.hold());
    }

    /// Every look the evaluator takes at a project's files goes through
    /// this module, on the thread it runs on, or a result kept with its
    /// reads could miss a change. Only the standard library's unpacking
    /// and the git checkouts in the cache look at the disk themselves.
    #[test]
    fn the_evaluator_reads_files_only_through_the_cache() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let direct = [
            "fs::read",
            "read_to_string(",
            "read_dir(",
            ".is_file()",
            ".is_dir()",
            ".exists()",
            "File::open",
            "fs::metadata(",
            // A recording is the thread's: no other may read for it.
            "thread::spawn",
            "thread::scope",
            "par_iter",
        ];
        let mut found = vec![];
        for path in entries(&src).unwrap() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if ["cache.rs", "standard.rs"].contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // A module's own tests write and read their scratch files.
            let code = text.split("#[cfg(test)]").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                let line = line.trim();
                let checkout = name == "sources.rs"
                    && (line.contains("target.is_dir()") || line.contains("temporary.exists()"));
                if !line.starts_with("//")
                    && !checkout
                    && !line.contains("cache::")
                    && direct.iter().any(|d| line.contains(d))
                {
                    found.push(format!("{name}:{}: {line}", n + 1));
                }
            }
        }
        assert!(
            found.is_empty(),
            "read past the cache:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn what_no_run_has_used_for_a_month_goes_and_what_one_used_stays() {
        let dir = scratch("prune");
        let (old, used, new) = (
            Key::new(&[b"old"]),
            Key::new(&[b"used"]),
            Key::new(&[b"new"]),
        );
        put_in(&dir, "test", &old, b"old");
        put_in(&dir, "test", &used, b"used");
        let ago = std::time::SystemTime::now() - UNUSED - PRUNED;
        for key in [&old, &used] {
            let file = std::fs::File::options()
                .write(true)
                .open(file(&dir, "test", key));
            file.unwrap().set_modified(ago).unwrap();
        }
        // Read since: used now.
        assert!(get_in(&dir, "test", &used).is_some());
        // Looked over once a day: just now, so nothing goes yet.
        put_in(&dir, "test", &new, b"new");
        assert!(get_in(&dir, "test", &old).is_some());
        let file = std::fs::File::options()
            .write(true)
            .open(file(&dir, "test", &old));
        file.unwrap().set_modified(ago).unwrap();
        // A day on, what no run has used for a month is gone.
        prune(&dir, "test", std::time::SystemTime::now() + PRUNED);
        assert_eq!(get_in(&dir, "test", &old), None);
        assert!(get_in(&dir, "test", &used).is_some());
        assert!(get_in(&dir, "test", &new).is_some());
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
