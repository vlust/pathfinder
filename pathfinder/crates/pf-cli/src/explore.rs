//! `pf library serve`: the library explorer, one library, live.
//!
//! The explorer is a page of its own, apart from the design viewer: it
//! shows one library as a project that loads it reads it, a type at a time.
//! This module reads the library into a directory of its own and keeps it
//! current while the server answers the page from there:
//!
//! - `index.html`, the page, the same for every library;
//! - `library.json`, the catalogue of this one library and the converted
//!   datasheets it keeps under `datasheets/<part number>/`;
//! - `sources.json`, every file's text by the label a load names it with,
//!   which the page shows a type's lines from and the editor opens;
//! - `library-status.json`, written last, whose `version` changes whenever
//!   the others did, and what the library holds as counts.
//!
//! The library is read again whenever one of its files changes, so a part
//! a session is writing appears as it is saved. The page's Add and Repair
//! start those sessions ([`crate::requests`]).
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use pf_eval::catalogue::{Kind, Library};
use serde_json::{json, Value};

use crate::{editor::Editor, requests, serve, sessions::Sessions, watch};

/// Read the library at `library`, serve its explorer at `address`, and
/// keep both current until stopped.
pub fn serve(
    library: &Path,
    address: &str,
    editor: Option<&str>,
    sessions: Sessions,
) -> Result<(), Box<dyn Error>> {
    let root = library
        .canonicalize()
        .map_err(|e| format!("{}: {e}", library.display()))?;
    // One folder per library, the same on every run, so runs leave nothing
    // behind but it.
    let output = std::env::temp_dir().join(format!("pf-library-{:016x}", {
        let mut hash = DefaultHasher::new();
        root.hash(&mut hash);
        hash.finish()
    }));
    fs::create_dir_all(&output)?;
    fs::write(output.join("index.html"), pf_build::render_explorer())?;
    let mut version = 0u64;
    publish(&root, &output, version)?;
    // The editor finds a file as a sheet in the library's directory would.
    let editor = Editor::find(editor, &root.join("_"), &output);
    let name = pf_eval::catalogue::library(&root)
        .map_or_else(|_| "the library".to_owned(), |library| library.name);
    let local = serve::Local {
        comments: None,
        editor,
        library: Some(root.clone()),
        requests: Some(requests::Store::new(&root, &name, sessions)),
    };
    let bound = serve::serve(&serve::address(address), &output, Some(local))?;
    eprintln!(
        "serving the explorer of {} at http://{bound}/; Ctrl-C to stop",
        root.display()
    );
    let mut previous = scan(&root, &output);
    loop {
        thread::sleep(Duration::from_millis(400));
        let now = scan(&root, &output);
        if now != previous {
            previous = now;
            version += 1;
            publish(&root, &output, version)?;
        }
    }
}

/// What the library is made of now: its sheets and the files they read,
/// and every file it keeps under `datasheets/`.
fn scan(root: &Path, output: &Path) -> BTreeMap<PathBuf, u64> {
    let mut files = BTreeMap::new();
    let _ = watch::snapshot(root, output, &mut files);
    for manifest in ["pathfinder.json", pf_eval::sources::LOCAL_MANIFEST] {
        let path = root.join(manifest);
        files.insert(path.clone(), fs::metadata(&path).map_or(0, |m| m.len()));
    }
    for (part, names) in datasheets(root) {
        for name in names {
            let path = root.join("datasheets").join(&part).join(name);
            files.insert(path.clone(), fs::metadata(&path).map_or(0, |m| m.len()));
        }
    }
    files
}

/// The files kept for each part under `datasheets/<part number>/`, by part
/// number; a folder of a folder is not read.
fn datasheets(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    let Ok(parts) = fs::read_dir(root.join("datasheets")) else {
        return found;
    };
    for part in parts.flatten().filter(|e| e.path().is_dir()) {
        let mut names: Vec<String> = fs::read_dir(part.path())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        found.insert(part.file_name().to_string_lossy().into_owned(), names);
    }
    found
}

/// Write what the page reads for the library as it is now; the status last,
/// so a page that sees the new version finds the files it names written.
fn publish(root: &Path, output: &Path, version: u64) -> Result<(), Box<dyn Error>> {
    let status = match pf_eval::catalogue::library(root) {
        Ok(library) => {
            let sources: BTreeMap<String, String> = (library.files.iter())
                .filter_map(|file| {
                    let text = fs::read_to_string(root.join(&file.path)).ok()?;
                    Some((format!("{}/{}", library.name, file.path), text))
                })
                .collect();
            let page = json!({"name": library.name, "files": library.files, "datasheets": datasheets(root)});
            write(&output.join("library.json"), &page)?;
            write(&output.join("sources.json"), &json!(sources))?;
            json!({"version": version, "state": "ready", "counts": counts(&library)})
        }
        Err(error) => json!({
            "version": version,
            "state": "failed",
            "error": format!("{}: {}", error.diagnostic.at, error.diagnostic.message),
        }),
    };
    write(&output.join("library-status.json"), &status)
}

/// What the status line counts: the types, those whose day of reading is
/// recorded, the values no source states, bought parts with no datasheet,
/// and files that do not read.
fn counts(library: &Library) -> Value {
    let (mut types, mut read, mut unread, mut missing) = (0, 0, 0, 0);
    for defined in library.files.iter().flat_map(|file| &file.defines) {
        if !matches!(
            defined.kind,
            Kind::Component | Kind::Conductor | Kind::Cable
        ) {
            continue;
        }
        types += 1;
        let Some(record) = &defined.record else {
            continue;
        };
        let ty = &record["type"];
        read += usize::from(ty["sourced"]["read"].is_string());
        unread += ty["sourced"]["unread"]
            .as_object()
            .map_or(0, |values| values.len());
        missing += usize::from(
            record["aspects"]["part"]["mpn"].is_string() && !ty["datasheet"].is_string(),
        );
    }
    let failed = library
        .files
        .iter()
        .filter(|file| file.error.is_some())
        .count();
    json!({"types": types, "read": read, "unread": unread, "missing": missing, "failed": failed})
}

fn write(path: &Path, value: &Value) -> Result<(), Box<dyn Error>> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec(value)?)?;
    fs::rename(&temporary, path)?;
    Ok(())
}
