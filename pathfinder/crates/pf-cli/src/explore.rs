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
//!   and where each name in it is defined, as a build keeps a sheet's for
//!   the viewer's Source view, which the page shows a type's file with;
//! - `footprint-<hash>.json`, for each footprint file a type names, the
//!   layout and the 3D scene of that one part ([`pf_board::layout::footprint`]),
//!   named by the file's label and its size and time, so one is made again
//!   only when its file changed; `library.json` names each with whether it
//!   has a model to see;
//! - `solid-<hash>.json` and `solid-front-<hash>.json`, the model on
//!   its carrier and its front projection, built together on first request;
//! - `library-status.json`, written last, whose `version` changes whenever
//!   the others did, and what the library holds as counts.
//!
//! Source changes rebuild out/library.sqlite. The page reads that database, so a part
//! a session is writing appears as it is saved. The page's Add and Repair
//! start those sessions ([`crate::requests`]).
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
    thread,
    time::Duration,
};

use pf_build::database;
use pf_eval::cache;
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
    let mut previous = scan(&root, &output);
    let modified = || {
        fs::metadata(database::path(&root))
            .and_then(|m| m.modified())
            .ok()
    };
    let mut version = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    let explorer = Arc::new(Explorer::new(&root, &output));
    let name = explorer
        .prepare(version)?
        .unwrap_or_else(|| "the library".to_owned());
    // The editor finds a file as a sheet in the library's directory would.
    let editor = Editor::find(editor, &root.join("_"), &output);
    let local = serve::Local {
        comments: None,
        editor,
        library: Some(explorer.clone()),
        requests: Some(requests::Store::new(&root, &name, sessions)),
        relay: None,
    };
    let bound = serve::serve(&serve::address(address), &output, Some(local))?;
    eprintln!(
        "serving the explorer of {} at http://{bound}/; Ctrl-C to stop",
        root.display()
    );
    let mut last_build = modified();
    loop {
        thread::sleep(Duration::from_millis(400));
        let now = scan(&root, &output);
        let db = modified();
        let rebuild = now != previous || (last_build.is_some() && db.is_none());
        if rebuild || db != last_build {
            previous = now;
            version += 1;
            explorer.publish(version, rebuild)?;
            last_build = modified();
        }
    }
}

/// The files named by the current catalogue. Only those names can request
/// a drawing, and the two views of a part share one conversion.
pub(crate) struct Explorer {
    pub root: PathBuf,
    pub output: PathBuf,
    drawings: RwLock<BTreeMap<String, Arc<Drawing>>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Drawing {
    path: PathBuf,
    name: String,
    aspects: Value,
    scene: String,
    front: String,
    #[serde(skip)]
    rendering: Mutex<()>,
}

impl Explorer {
    pub fn new(root: &Path, output: &Path) -> Self {
        Self {
            root: root.into(),
            output: output.into(),
            drawings: RwLock::default(),
        }
    }

    pub fn prepare(&self, version: u64) -> Result<Option<String>, Box<dyn Error>> {
        fs::create_dir_all(&self.output)?;
        fs::write(self.output.join("index.html"), pf_build::render_explorer())?;
        let Some(key) = self.key() else {
            return self.publish(version, true);
        };
        if let Some(name) = self.restore(&key, version) {
            return Ok(Some(name));
        }
        let (result, reads) = cache::recording(|| self.publish(version, true));
        let Some(name) = result? else { return Ok(None) };
        self.save(&key, &name, reads);
        Ok(Some(name))
    }

    fn save(&self, key: &cache::Key, name: &str, reads: cache::Reads) -> Option<()> {
        let (complete, outputs) = cache::recording(|| {
            cache::read(database::path(&self.root)).ok()?;
            cache::read(self.output.join("library.json")).ok()?;
            cache::read(self.output.join("sources.json")).ok()?;
            Some(())
        });
        complete?;
        let status: Value =
            serde_json::from_slice(&fs::read(self.output.join("library-status.json")).ok()?)
                .ok()?;
        let drawings = self.drawings.read().unwrap();
        let unique: Vec<_> = drawings
            .iter()
            .filter(|(file, drawing)| **file == drawing.scene)
            .map(|(_, drawing)| drawing.as_ref())
            .collect();
        let bytes = serde_json::to_vec(&(reads, outputs, name, status, unique)).ok()?;
        cache::put("explorer", key, &bytes);
        Some(())
    }

    // Include the watcher's snapshot for new datasheets, pictures and models.
    // The recorded reads also cover dependencies outside the library.
    fn key(&self) -> Option<cache::Key> {
        Some(cache::Key::new(&[
            self.root.as_os_str().as_encoded_bytes(),
            self.output.as_os_str().as_encoded_bytes(),
            pf_eval::standard_root()
                .ok()?
                .as_os_str()
                .as_encoded_bytes(),
            &serde_json::to_vec(&scan(&self.root, &self.output)).ok()?,
        ]))
    }

    fn restore(&self, key: &cache::Key, version: u64) -> Option<String> {
        let bytes = cache::get("explorer", key)?;
        let (reads, outputs, name, mut status, saved): (
            cache::Reads,
            cache::Reads,
            String,
            Value,
            Vec<Drawing>,
        ) = serde_json::from_slice(&bytes).ok()?;
        if !reads.hold() || !outputs.hold() {
            return None;
        }
        let mut drawings = BTreeMap::new();
        for drawing in saved {
            let drawing = Arc::new(drawing);
            drawings.insert(drawing.scene.clone(), drawing.clone());
            drawings.insert(drawing.front.clone(), drawing);
        }
        *self.drawings.write().unwrap() = drawings;
        status["version"] = version.into();
        write(&self.output.join("library-status.json"), &status).ok()?;
        Some(name)
    }

    pub fn drawing(&self, file: &str) -> Option<Vec<u8>> {
        let drawing = self.drawings.read().unwrap().get(file)?.clone();
        let _guard = drawing.rendering.lock().unwrap();
        let path = self.output.join(file);
        if let Ok(bytes) = fs::read(&path) {
            return Some(bytes);
        }
        let result = (|| -> Result<Vec<u8>, Box<dyn Error>> {
            let bytes = fs::read(&drawing.path)?;
            let (scene, front) = pf_build::part_drawings(&drawing.name, &drawing.aspects, &bytes)?;
            write(&self.output.join(&drawing.scene), &json!({"scene": scene}))?;
            write(&self.output.join(&drawing.front), &json!({"front": front}))?;
            Ok(fs::read(path)?)
        })();
        Some(result.unwrap_or_else(|error| {
            let label = pf_build::part_solid(&drawing.aspects)["file"]
                .as_str()
                .unwrap_or(&drawing.name);
            json!({"error": format!("{label}: {error}")})
                .to_string()
                .into_bytes()
        }))
    }
}

/// What the library is made of now: its sheets and the files they read,
/// and every file it keeps under `datasheets/`.
pub(crate) fn scan(root: &Path, output: &Path) -> BTreeMap<PathBuf, u64> {
    let mut files = BTreeMap::new();
    let _ = watch::snapshot(root, output, &mut files);
    // Also notice images added by hand or restored by Git.
    let mut dirs = vec![root.join("pictures")];
    for (_, part) in package_parts(root) {
        let photos = part.join("pictures");
        if photos.is_dir() {
            dirs.push(photos);
        }
    }
    while let Some(dir) = dirs.pop() {
        if dir.is_symlink() {
            continue;
        }
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path)
            } else if database::is_picture(&path) {
                let mut hash = DefaultHasher::new();
                fs::metadata(&path)
                    .map(|m| (m.len(), m.modified().ok()))
                    .ok()
                    .hash(&mut hash);
                files.insert(path, hash.finish());
            }
        }
    }
    let usages = root.join("out/usages");
    files.retain(|path, _| !path.starts_with(&usages));
    for manifest in ["pathfinder.json", pf_eval::sources::LOCAL_MANIFEST] {
        let path = root.join(manifest);
        let mut hash = DefaultHasher::new();
        fs::read(&path).ok().hash(&mut hash);
        files.insert(path, hash.finish());
    }
    for (_, dir) in sheet_directories(root) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_file()) {
                files.insert(entry.path(), entry.metadata().map_or(0, |m| m.len()));
            }
        }
    }
    files
}

fn directories(root: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            (!name.starts_with('.') && entry.file_type().ok()?.is_dir())
                .then(|| (name, entry.path()))
        })
}

/// A package keeps a family definition alongside its parts. Do not follow
/// symlinks or walk arbitrary subtrees to find files served by the explorer.
fn package_parts(root: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    directories(root)
        .filter(|(name, dir)| dir.join(format!("{name}.star")).is_file())
        .flat_map(|(_, dir)| directories(&dir))
}

pub fn sheet_directories(root: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let local = package_parts(root).filter_map(|(name, part)| {
        let dir = part.join("datasheets");
        fs::symlink_metadata(&dir)
            .is_ok_and(|m| m.is_dir())
            .then_some((name, dir))
    });
    local.chain(directories(&root.join("datasheets")))
}

fn datasheets(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    for (part, dir) in sheet_directories(root) {
        let mut names: Vec<_> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        found.entry(part).or_insert(names);
    }
    found
}

/// Keep the same database as `pf library build`. An external build only
/// needs to be read again. Source edits first regenerate the database.
fn compiled(root: &Path, rebuild: bool) -> Result<database::Compiled, Box<dyn Error>> {
    if rebuild {
        database::explorer(root)
    } else {
        database::read_library(&database::path(root), root)
    }
}

impl Explorer {
    /// Write what the page reads for the library as it is now; the status last,
    /// so a page that sees the new version finds the files it names written.
    pub fn publish(&self, version: u64, rebuild: bool) -> Result<Option<String>, Box<dyn Error>> {
        let (root, output) = (&self.root, &self.output);
        let mut drawings = BTreeMap::new();
        let mut name = None;
        let status = match compiled(root, rebuild) {
            Ok(database::Compiled { library, pictures }) => {
                name = Some(library.name.clone());
                let mut kept = std::collections::BTreeSet::new();
                let page = json!({
                    "name": library.name,
                    "database": "out/library.sqlite",
                    "pictures":pictures,
                    "files": library.files,
                    "datasheets": datasheets(root),
                    "footprints": footprints(root, output, &library, &mut kept)?,
                    "solids": solids(root, &library, &mut drawings),
                });
                kept.extend(drawings.keys().cloned());
                sweep(output, &kept)?;
                write(&output.join("library.json"), &page)?;
                write(&output.join("sources.json"), &sources(root, &library))?;
                json!({"version": version, "state": "ready", "counts": counts(&library)})
            }
            Err(error) => json!({
                "version": version,
                "state": "failed",
                "error": error.to_string(),
            }),
        };
        *self.drawings.write().unwrap() = drawings;
        write(&output.join("library-status.json"), &status)?;
        Ok(name)
    }
}

/// Every file of the library, and every file a name in one leads to, as
/// the viewer's Source view reads a sheet: by label, its text and its names,
/// each `[line, from, to, file, line, column]`.
fn sources(root: &Path, library: &Library) -> Value {
    let Ok(roots) = pf_eval::ModuleRoots::for_file(&root.join("_")) else {
        return json!({});
    };
    let files: Vec<PathBuf> = (library.files.iter())
        .map(|file| root.join(&file.path))
        .collect();
    let read = pf_eval::navigation::files(&roots, &files);
    let sheets: serde_json::Map<String, Value> = (read.into_iter())
        .map(|(label, file)| {
            let names: Vec<Value> = (file.names.into_iter())
                .map(|n| {
                    json!([
                        n.line,
                        n.from,
                        n.to,
                        n.to_place.file,
                        n.to_place.line,
                        n.to_place.column
                    ])
                })
                .collect();
            (
                label.clone(),
                json!({"file": label, "text": file.text, "names": names}),
            )
        })
        .collect();
    Value::Object(sheets)
}

/// The files of this library a type names in one of its aspects (`footprint`
/// or `solid`), by label.
fn named<'a>(library: &'a Library, aspect: &str) -> std::collections::BTreeSet<&'a str> {
    let prefix = format!("{}/", library.name);
    (library.files.iter())
        .flat_map(|file| &file.defines)
        .filter_map(|defined| defined.record.as_ref()?["aspects"][aspect]["file"].as_str())
        .filter(|label| label.starts_with(&prefix))
        .collect()
}

/// The file beside the page for what is made of the file at `label` as it
/// is now: named by its label, size and time, so it is made again only
/// when the file changed.
fn beside(kind: &str, label: &str, meta: &fs::Metadata) -> String {
    let mut hash = DefaultHasher::new();
    (label, meta.len(), meta.modified().ok()).hash(&mut hash);
    format!("{kind}-{:016x}.json", hash.finish())
}

/// The footprint of each type that names one in this library, by the
/// file's label: the file beside the page holding its layout and scene and
/// whether it has a solid to see, or why there is none. Reading a footprint
/// is quick and its model's triangles are not, so the scene is made again
/// only for a file that changed.
fn footprints(
    root: &Path,
    output: &Path,
    library: &Library,
    kept: &mut std::collections::BTreeSet<String>,
) -> Result<Value, Box<dyn Error>> {
    let mut found = serde_json::Map::new();
    for label in named(library, "footprint") {
        let path = root.join(&label[library.name.len() + 1..]);
        cache::modified(&path);
        let read = fs::metadata(&path)
            .map_err(|e| e.to_string())
            .and_then(|meta| {
                let text = cache::read_to_string(&path).map_err(|e| e.to_string())?;
                let layout =
                    pf_board::layout::footprint(label, &text).map_err(|e| e.to_string())?;
                Ok((layout, meta))
            });
        let (layout, meta) = match read {
            Ok(read) => read,
            Err(error) => {
                found.insert(label.into(), json!({"error": format!("{label}: {error}")}));
                continue;
            }
        };
        let file = beside("footprint", label, &meta);
        let solid = (layout.footprints.iter())
            .flat_map(|footprint| &footprint.models)
            .any(|model| {
                !model.hidden
                    && (model.embedded.as_ref())
                        .is_some_and(|name| layout.models.contains_key(name))
            });
        if !output.join(&file).exists() {
            let scene = pf_board::scene::part(&layout);
            write(
                &output.join(&file),
                &json!({"layout": layout, "scene": scene}),
            )?;
        }
        cache::is_file(output.join(&file));
        found.insert(label.into(), json!({"file": file, "solid": solid}));
        kept.insert(file);
    }
    Ok(Value::Object(found))
}

/// Register the two drawing URLs without reading or tessellating a model.
/// Include the type, placement and file metadata in their cache keys.
fn solids(root: &Path, library: &Library, drawings: &mut BTreeMap<String, Arc<Drawing>>) -> Value {
    let prefix = format!("{}/", library.name);
    let mut found = serde_json::Map::new();
    for file in &library.files {
        for defined in &file.defines {
            let Some(aspects) = defined.record.as_ref().map(|r| &r["aspects"]) else {
                continue;
            };
            let solid = pf_build::part_solid(aspects);
            let Some(label) = solid["file"].as_str() else {
                continue;
            };
            let key = format!("{}:{}", file.path, defined.name);
            let Some(inside) = label.strip_prefix(&prefix) else {
                let error = format!("{label} is not in {}", library.name);
                found.insert(key, json!({"error": error}));
                continue;
            };
            let path = root.join(inside);
            cache::modified(&path);
            let meta = match fs::metadata(&path) {
                Ok(meta) => meta,
                Err(error) => {
                    found.insert(key, json!({"error": format!("{label}: {error}")}));
                    continue;
                }
            };
            let placing = [
                solid,
                &aspects["mount"],
                &aspects["part"]["width"],
                &aspects["part"]["height"],
            ];
            // The scene and its notes also identify the type. Variants
            // sharing a STEP must not inherit the first one's name.
            let made = beside("solid", &format!("{key} {label} {placing:?}"), &meta);
            // Keep the projection separate so opening Layout never needs
            // to transfer the whole tessellated model.
            let front = made.replacen("solid-", "solid-front-", 1);
            let drawing = Arc::new(Drawing {
                path,
                name: defined.name.clone(),
                aspects: aspects.clone(),
                scene: made.clone(),
                front: front.clone(),
                rendering: Mutex::new(()),
            });
            drawings.insert(made.clone(), drawing.clone());
            drawings.insert(front.clone(), drawing);
            found.insert(key, json!({"file": made, "front": front}));
        }
    }
    Value::Object(found)
}

/// Remove what was written beside the page for a file no type names any
/// longer, or for one that changed since.
fn sweep(output: &Path, kept: &std::collections::BTreeSet<String>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(output)?.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let made = file.starts_with("footprint-") || file.starts_with("solid-");
        if made && file.ends_with(".json") && !kept.contains(&file) {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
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
