//! `pf develop`: a project as one workspace, served to a browser.
//!
//! A project is the folder of its `pathfinder.json`, which names its designs
//! and its libraries. The workspace builds every design, keeps each build
//! current as the files it reads are saved, and serves one page that holds
//! them all:
//!
//! - `/` is the project browser, drawing, review and design session;
//! - `/designs/<name>/` is a design's viewer, as `pf watch` serves one: its
//!   build, its comments, the editor and an agent's relay;
//! - `/libraries/<name>/` is a library's explorer, as `pf library serve`
//!   serves one;
//! - `/workspace/...` is the workspace's own API ([`site`]);
//! - `/agent/...` is the relay of the design the person has in front of
//!   them, so `pf mcp` reaches what they see.
//!
//! Every change is shown against a commit, `HEAD` unless the person chose
//! another: the workspace builds each design again from that commit's tree
//! ([`git::Repo::extract`]) and writes it beside the current build as
//! `baseline.json`, which the viewer marks the current build against, and
//! `changes.json`, every record that differs, by field. Nothing is written
//! into the project but what a person or an agent saves there, and the
//! comments beside each root sheet.
//!
//! The builds are written to a folder of the cache, one per project, so a
//! workspace opened again starts from where the last left off.

mod git;
pub mod new;
mod resume;
mod site;
pub(crate) mod threads;

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock, RwLock,
    },
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{json, Value};

use crate::{
    comments,
    editor::Editor,
    explore, publish, requests,
    serve::{self, Local, Mount},
    sessions::Sessions,
    watch,
};

/// How a workspace is opened.
pub struct Options {
    /// A folder in the project, or the folder of its manifest.
    pub project: PathBuf,
    /// The address it is served at.
    pub serve: String,
    /// Open it in the browser once it is served.
    pub browser: bool,
    pub sessions: Sessions,
    pub editor: Option<String>,
    /// What changes are compared with: a commit, a branch or a tag.
    pub base: String,
}

/// One design of the workspace, and where its build is served from.
pub(crate) struct Design {
    name: String,
    /// The root sheet, absolute.
    root: PathBuf,
    /// The root sheet from the project's folder.
    relative: String,
    output: PathBuf,
    mount: Arc<Mount>,
    state: Mutex<DesignState>,
}

#[derive(Clone, Default, Serialize, serde::Deserialize)]
struct DesignState {
    /// `waiting`, `building`, `ready` or `failed`.
    #[serde(skip)]
    state: &'static str,
    error: Option<String>,
    /// Revisions of the last successfully published page.
    graph: Option<String>,
    viewer: Option<String>,
    /// How the build differs from the commit compared with, counted.
    #[serde(skip)]
    changes: Option<Value>,
    /// The findings that fail, and those that lack what they need.
    findings: Option<Value>,
    /// The commit the build is compared with now, once it is built.
    #[serde(skip)]
    base: Option<String>,
    /// The path of the design's root instance, once it has built.
    instance: Option<String>,
    empty: bool,
    /// The libraries the build read, by name, so a change to one rebuilds
    /// only the designs that use it.
    libraries: BTreeSet<String>,
    #[serde(skip)]
    built: bool,
}

/// One library of the workspace, and its explorer.
pub(crate) struct Library {
    name: String,
    explorer: Arc<explore::Explorer>,
    mount: Arc<Mount>,
    version: AtomicU64,
}

pub(crate) struct Workspace {
    project: PathBuf,
    manifest: PathBuf,
    manifest_lock: Mutex<()>,
    name: String,
    /// The address it is served at, once bound.
    address: OnceLock<String>,
    cache: PathBuf,
    sessions: Sessions,
    editor: Option<String>,
    repo: Option<git::Repo>,
    designs: RwLock<Vec<Arc<Design>>>,
    libraries: RwLock<Option<Vec<Arc<Library>>>>,
    /// What the manifest could not say, where it cannot be read.
    trouble: Mutex<Option<String>>,
    /// What the person chose to compare with, and the commit it names.
    reference: Mutex<String>,
    base: Mutex<Option<git::Base>>,
    /// The design files that differ from the base.
    files: Mutex<Vec<git::FileChange>>,
    /// Raised by every change a page reads, so it asks again.
    revision: AtomicU64,
    /// The design the person has in front of them: `/agent` reaches it.
    focus: Mutex<Option<String>>,
    /// Set by a request that changed what the loop should look at.
    wake: AtomicBool,
    threads: Arc<threads::Threads>,
}

/// Open the project at `options.project` as a workspace and serve it until
/// the process ends.
pub fn develop(options: Options) -> Result<(), Box<dyn Error>> {
    let start = std::path::absolute(&options.project)?;
    let manifest = pf_eval::library_manifest(&start.join("_")).ok_or_else(|| {
        format!(
            "no pathfinder.json in {} or above it: `pf new` makes a project",
            start.display()
        )
    })?;
    let project = manifest.parent().unwrap().canonicalize()?;
    let manifest = project.join("pathfinder.json");
    let name = project
        .file_name()
        .map_or_else(|| "project".into(), |n| n.to_string_lossy().into_owned());
    let cache = pf_eval::sources::cache_root()
        .join("workspaces")
        .join(format!("{name}-{:016x}", {
            let mut hash = DefaultHasher::new();
            project.hash(&mut hash);
            hash.finish()
        }));
    fs::create_dir_all(&cache)?;
    let address = serve::address(&options.serve);
    let workspace = Arc::new(Workspace {
        repo: git::Repo::find(&project),
        threads: Arc::new(threads::Threads::new(&project)),
        project,
        manifest,
        manifest_lock: Mutex::new(()),
        name,
        address: OnceLock::new(),
        cache,
        sessions: options.sessions,
        editor: options.editor,
        designs: RwLock::new(vec![]),
        libraries: RwLock::new(None),
        trouble: Mutex::new(None),
        reference: Mutex::new(options.base),
        base: Mutex::new(None),
        files: Mutex::new(vec![]),
        revision: AtomicU64::new(1),
        focus: Mutex::new(None),
        wake: AtomicBool::new(false),
    });
    // Bound first: what a session is told of where the person reads a
    // design names the address it is served at.
    let bound = serve::serve_site(&address, workspace.clone())?;
    let _ = workspace.address.set(bound.to_string());
    {
        let _guard = workspace.manifest_lock.lock().unwrap();
        let trouble = workspace.mount_designs();
        let url = format!("http://{bound}/");
        eprintln!(
            "workspace {} serving {url}; Ctrl-C to stop",
            workspace.project.display()
        );
        if options.browser {
            show(&url);
        }
        workspace.mount_libraries(trouble);
    }
    workspace.run()
}

/// Open `url` in the person's browser; where none opens, the address
/// printed is enough.
fn show(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// A word for a folder name from a design's or a library's name.
fn folder(kind: &str, name: &str) -> String {
    format!("{kind}-{name}")
}

/// Git archives omit the reader's local manifest. Use an explicit working
/// copy on both sides when the committed library pin is unchanged. A change
/// of pin, and libraries inside the repository, must still compare as written.
fn comparison_libraries(manifest: &Path, root: &Path) -> BTreeMap<String, PathBuf> {
    use pf_eval::sources::{read, Source, LOCAL_MANIFEST};
    let local = manifest.with_file_name(LOCAL_MANIFEST);
    if !pf_eval::cache::is_file(&local) {
        return BTreeMap::new();
    }
    let Some(then) = pf_eval::library_manifest(root) else {
        return BTreeMap::new();
    };
    let (Ok(copies), Ok(current), Ok(previous)) = (read(&local), read(manifest), read(&then))
    else {
        return BTreeMap::new();
    };
    copies
        .into_iter()
        .filter_map(|(name, source)| {
            let Source::Directory(folder) = source else {
                return None;
            };
            let pin = current.iter().find(|(key, _)| key == &name)?;
            (matches!(pin.1, Source::Git { .. }) && previous.contains(pin))
                .then_some((name, folder))
        })
        .collect()
}

fn track_database(library: &Library, files: &mut BTreeMap<PathBuf, u64>) {
    let path = pf_build::database::path(&library.explorer.root);
    let mut hash = DefaultHasher::new();
    fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .hash(&mut hash);
    files.insert(path, hash.finish());
}

impl Workspace {
    fn bump(&self) {
        self.revision.fetch_add(1, Ordering::SeqCst);
    }

    fn designs(&self) -> Vec<Arc<Design>> {
        self.designs.read().unwrap().clone()
    }

    fn libraries(&self) -> Vec<Arc<Library>> {
        self.libraries.read().unwrap().clone().unwrap_or_default()
    }

    pub(crate) fn design(&self, name: &str) -> Option<Arc<Design>> {
        self.designs().into_iter().find(|d| d.name == name)
    }

    /// What a session started from a comment is told of where the person
    /// reads the design.
    fn reading(&self, design: &str, root: &str) -> String {
        format!(
            "Work on design `{design}` only. Its root sheet is `{root}`. The person reviews your edits live at http://{address}/#design/{design}. \
             Answer questions here. After making changes, check the design and wait for review. \
             Only when the person explicitly approves (for example, LGTM), commit just the reviewed changes for this design, \
             including its manifest entry if new. Leave unrelated edits and staged work untouched. Do not push. \
             The viewer relay (`pf mcp --serve {address}`) follows the open design. Verify its identity before using it.",
            address = self.address.get().map_or("127.0.0.1:8000", String::as_str)
        )
    }

    /// Read the manifest's designs and libraries, keeping the mount of
    /// each one that is still named the same way, so an open page keeps
    /// its comments and its relay.
    fn read_manifest(&self) {
        let _guard = self.manifest_lock.lock().unwrap();
        self.reload_manifest();
    }

    fn reload_manifest(&self) {
        let trouble = self.mount_designs();
        self.mount_libraries(trouble);
    }

    fn mount_designs(&self) -> Vec<String> {
        let mut trouble = vec![];
        let named = pf_eval::sources::designs(&self.manifest).unwrap_or_else(|refused| {
            trouble.push(format!("{}: {}", refused.at, refused.message));
            vec![]
        });
        let old = self.designs();
        let mut designs = vec![];
        for (name, root) in named {
            if let Some(kept) = old.iter().find(|d| d.name == name && d.root == root) {
                designs.push(kept.clone());
                continue;
            }
            if !root.is_file() {
                trouble.push(format!("design {name:?}: {} is not a file", root.display()));
                continue;
            }
            let output = self.cache.join(folder("design", &name));
            let _ = fs::create_dir_all(&output);
            // Until its first build, a design's page says so and looks again.
            if !output.join("index.html").is_file() {
                let _ = publish(
                    &output.join("index.html"),
                    &placeholder(&name, "Building…", false),
                );
            }
            let relative = root
                .strip_prefix(&self.project)
                .unwrap_or(&root)
                .to_string_lossy()
                .into_owned();
            let local = Local {
                comments: Some(comments::Store::in_workspace(
                    &root,
                    &self.project,
                    self.sessions.clone(),
                    self.reading(&name, &relative),
                    self.threads.clone(),
                    name.clone(),
                )),
                editor: Editor::find(self.editor.as_deref(), &root, &output),
                library: None,
                requests: None,
                relay: Some(Default::default()),
            };
            designs.push(Arc::new(Design {
                name,
                root,
                relative,
                mount: Arc::new(Mount {
                    root: output.clone(),
                    local: Some(local),
                }),
                output,
                state: Mutex::new(DesignState {
                    state: "waiting",
                    ..Default::default()
                }),
            }));
        }
        // A new library can take time to compile. Let open browsers use the
        // design mounts (including their last good builds) immediately.
        *self.designs.write().unwrap() = designs;
        let mut focus = self.focus.lock().unwrap();
        if focus
            .as_ref()
            .is_none_or(|name| self.design(name).is_none())
        {
            *focus = self.designs().first().map(|d| d.name.clone());
        }
        drop(focus);
        self.bump();
        trouble
    }

    fn mount_libraries(&self, mut trouble: Vec<String>) {
        let roots = pf_eval::library_roots(&self.project.join("_"), &Default::default())
            .unwrap_or_else(|error| {
                trouble.push(error.to_string());
                BTreeMap::new()
            });
        let old = self.libraries();
        let mut libraries = vec![];
        for (name, root) in roots {
            if let Some(kept) = old
                .iter()
                .find(|l| l.name == name && l.explorer.root == root)
            {
                libraries.push(kept.clone());
                continue;
            }
            let output = self.cache.join(folder("library", &name));
            let explorer = Arc::new(explore::Explorer::new(&root, &output));
            let label = match explorer.prepare(0) {
                Ok(value) => value.unwrap_or_else(|| name.clone()),
                Err(error) => {
                    trouble.push(format!("library {name:?}: {error}"));
                    continue;
                }
            };
            let local = Local {
                comments: None,
                editor: Editor::find(self.editor.as_deref(), &root.join("_"), &output),
                library: Some(explorer.clone()),
                requests: Some(requests::Store::new(&root, &label, self.sessions.clone())),
                relay: None,
            };
            libraries.push(Arc::new(Library {
                name,
                mount: Arc::new(Mount {
                    root: output.clone(),
                    local: Some(local),
                }),
                explorer,
                version: AtomicU64::new(0),
            }));
        }
        *self.libraries.write().unwrap() = Some(libraries);
        *self.trouble.lock().unwrap() = (!trouble.is_empty()).then(|| trouble.join("\n"));
        self.bump();
    }

    /// Every file the designs and libraries read: the project's, the
    /// standard library's, each library's and the manifests.
    fn scan(&self) -> BTreeMap<PathBuf, u64> {
        let mut files = BTreeMap::new();
        // The standard library is read where `PF_STD` names it, or from
        // the copy this binary unpacks.
        let mut roots = vec![self.project.clone()];
        roots.extend(pf_eval::standard_root());
        for root in roots {
            let _ = watch::snapshot(&root, &self.cache, &mut files);
        }
        for library in self.libraries() {
            files.extend(explore::scan(
                &library.explorer.root,
                &library.explorer.output,
            ));
            track_database(&library, &mut files);
        }
        for manifest in [
            self.manifest.clone(),
            self.manifest
                .with_file_name(pf_eval::sources::LOCAL_MANIFEST),
        ] {
            let mut hash = DefaultHasher::new();
            fs::read(&manifest).map_err(|e| e.kind()).hash(&mut hash);
            files.insert(manifest, hash.finish());
        }
        files
    }

    /// The commit the person's choice names now. True when it moved.
    fn refresh_base(&self) -> bool {
        let Some(repo) = &self.repo else {
            return false;
        };
        let reference = self.reference.lock().unwrap().clone();
        let base = repo.resolve(&reference);
        // The state endpoint can still report build progress during extraction.
        if *self.base.lock().unwrap() == base {
            return false;
        }
        if let Some(base) = &base {
            let tree = self.cache.join("trees").join(&base.commit);
            if let Err(error) = repo.extract(&base.commit, &tree) {
                eprintln!("workspace: {error}");
                return false;
            }
            // Only the tree compared with now is kept.
            if let Ok(entries) = fs::read_dir(self.cache.join("trees")) {
                for entry in entries.flatten() {
                    if entry.path() != tree && entry.path().is_dir() {
                        let _ = fs::remove_dir_all(entry.path());
                    }
                }
            }
        }
        *self.base.lock().unwrap() = base;
        self.refresh_files();
        true
    }

    /// The design files that differ from the base, read again.
    fn refresh_files(&self) {
        let (Some(repo), Some(base)) = (&self.repo, self.base.lock().unwrap().clone()) else {
            return;
        };
        match repo.changes(&base.commit) {
            Ok(files) => {
                let mut held = self.files.lock().unwrap();
                if *held != files {
                    *held = files;
                    drop(held);
                    self.bump();
                }
            }
            Err(error) => eprintln!("workspace: {error}"),
        }
    }

    /// Build what changed, for as long as the process runs.
    fn run(&self) -> Result<(), Box<dyn Error>> {
        let mut previous = self.scan();
        // The current drawings can build while Git prepares the comparison.
        // Bound simultaneous builds: each holds a design's full 3D scenes.
        let designs = self.designs();
        let viewer = pf_build::viewer_revision();
        let workers = designs.len().min(3);
        let queue = Mutex::new(designs.into_iter());
        thread::scope(|scope| {
            scope.spawn(|| self.refresh_base());
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let Some(design) = queue.lock().unwrap().next() else {
                        break;
                    };
                    if let Some(state) = resume::page(&design, &viewer) {
                        self.set(&design, state);
                    } else {
                        self.build(&design);
                    }
                });
            }
        });
        let mut checked = Instant::now();
        loop {
            self.compare_all();
            thread::sleep(Duration::from_millis(300));
            let woken = self.wake.swap(false, Ordering::SeqCst);
            if woken || checked.elapsed() > Duration::from_millis(1500) {
                checked = Instant::now();
                if self.refresh_base() {
                    continue;
                }
            }
            let mut now = self.scan();
            if now == previous {
                continue;
            }
            let changed: BTreeSet<&PathBuf> = now
                .iter()
                .filter(|(path, hash)| previous.get(*path) != Some(hash))
                .map(|(path, _)| path)
                .chain(previous.keys().filter(|path| !now.contains_key(*path)))
                .collect();
            let manifests = changed.iter().any(|path| {
                path.file_name().is_some_and(|n| {
                    n == "pathfinder.json" || n == pf_eval::sources::LOCAL_MANIFEST
                })
            });
            if manifests {
                self.read_manifest();
            }
            let std = pf_eval::standard_root().ok();
            let libraries = self.libraries();
            let touched: Vec<Arc<Library>> = libraries
                .iter()
                .filter(|l| {
                    changed.contains(&pf_build::database::path(&l.explorer.root))
                        || changed
                            .iter()
                            .any(|path| path.starts_with(&l.explorer.root))
                })
                .cloned()
                .collect();
            let dependencies_changed = manifests
                || !touched.is_empty()
                || changed
                    .iter()
                    .any(|path| std.as_ref().is_some_and(|s| path.starts_with(s)));
            let mut published = vec![];
            for library in &touched {
                let db = pf_build::database::path(&library.explorer.root);
                let rebuild = !db.exists()
                    || changed
                        .iter()
                        .any(|path| path.starts_with(&library.explorer.root) && **path != db);
                let version = library.version.fetch_add(1, Ordering::SeqCst) + 1;
                if let Err(error) = library.explorer.publish(version, rebuild) {
                    eprintln!("workspace: library {}: {error}", library.name);
                } else if rebuild {
                    published.push(library);
                }
            }
            let mut dirty: Vec<Arc<Design>> = self
                .designs()
                .into_iter()
                .filter(|design| {
                    let folder = design.root.parent().unwrap_or(&self.project);
                    let state = design.state.lock().unwrap();
                    manifests
                        || !state.built
                        || changed.iter().any(|path| {
                            path.starts_with(folder)
                                || std.as_ref().is_some_and(|std| path.starts_with(std))
                        })
                        || touched.iter().any(|l| state.libraries.contains(&l.name))
                })
                .collect();
            // A new design should open before the other designs rebuild.
            dirty.sort_by_key(|design| design.state.lock().unwrap().built);
            for library in published {
                track_database(library, &mut now);
            }
            previous = now;
            self.refresh_files();
            for design in dirty {
                if dependencies_changed {
                    design.state.lock().unwrap().base = None;
                }
                self.build(&design);
            }
            self.bump();
        }
    }

    /// Bring every design's comparison to the base, where it is not yet.
    fn compare_all(&self) {
        let base = self.base.lock().unwrap().clone();
        for design in self.designs() {
            let compared = design.state.lock().unwrap().base.clone();
            let wanted = base.as_ref().map(|b| b.commit.clone());
            if compared != wanted {
                self.compare(&design, base.as_ref());
            }
        }
    }

    /// Build one design as its files are now, and compare it with the
    /// baseline already written.
    fn build(&self, design: &Design) {
        let mut state = design.state.lock().unwrap().clone();
        state.state = "building";
        self.set(design, state.clone());
        let output = &design.output;
        let (result, reads) =
            pf_eval::cache::recording(|| -> Result<pf_build::Built, Box<dyn Error>> {
                let built = pf_build::load(&design.root, BTreeMap::new(), &[])?;
                let page = pf_build::render_live_html(&built, None)?;
                crate::publish_pages(output, &page)?;
                state.graph = Some(page.graph);
                state.viewer = Some(page.viewer);
                publish(
                    &output.join("design.json"),
                    &(serde_json::to_string(&built)? + "\n"),
                )?;
                publish(
                    &output.join("sources.json"),
                    &serde_json::to_string(&built.sources)?,
                )?;
                Ok(built)
            });
        match result {
            Ok(built) => {
                state.libraries = built
                    .sources
                    .keys()
                    .filter_map(|label| label.strip_prefix('@')?.split_once('/'))
                    .map(|(name, _)| name.to_owned())
                    .collect();
                let findings = &built.derived.findings;
                let count = |outcome| findings.iter().filter(|f| f.outcome == outcome).count();
                state.findings = Some(json!({
                    "fail": count(pf_build::Outcome::Fail),
                    "insufficient": count(pf_build::Outcome::Insufficient),
                }));
                state.instance = Some(built.design.root.clone());
                state.empty = built.design.instances.len() == 1 && built.design.nets.is_empty();
                state.state = "ready";
                state.error = None;
                state.built = true;
                let commit = built.commit.clone();
                drop(built);
                if output.join("index.html").is_file() {
                    resume::save_page(design, reads, &state, commit);
                } else {
                    state.state = "failed";
                }
                state.changes = self.write_changes(design, state.base.as_deref());
            }
            Err(error) => {
                state.state = "failed";
                state.error = Some(error.to_string());
                state.built = true;
                // A page that never had a build shows why there is none.
                if !output.join("design.json").is_file() {
                    let _ = publish(
                        &output.join("index.html"),
                        &placeholder(&design.name, &error.to_string(), true),
                    );
                }
            }
        }
        self.set(design, state);
    }

    /// Build what `base` holds of one design, write it as the baseline, and
    /// compare the current build with it.
    fn compare(&self, design: &Design, base: Option<&git::Base>) {
        let output = &design.output;
        let mut state = design.state.lock().unwrap().clone();
        if let (Some(base), Some(graph)) = (base, &state.graph) {
            if state.state == "ready" {
                if let Some(changes) = resume::comparison(design, graph, &base.commit) {
                    state.base = Some(base.commit.clone());
                    state.changes = Some(changes);
                    self.set(design, state);
                    return;
                }
            }
        }
        let then = base.and_then(|base| {
            let prefix = self.repo.as_ref().map_or("", |r| r.prefix());
            let root = self
                .cache
                .join("trees")
                .join(&base.commit)
                .join(prefix)
                .join(&design.relative);
            root.is_file().then_some(root)
        });
        let (written, reads) = pf_eval::cache::recording(|| {
            then.and_then(|root| {
                let libraries = comparison_libraries(&self.manifest, &root);
                match pf_build::load_with_libraries(
                    &root,
                    BTreeMap::new(),
                    &[],
                    pf_build::Wanted::Everything,
                    libraries,
                ) {
                    Ok(built) => {
                        let json = serde_json::to_string(&built).ok()?;
                        publish(&output.join("baseline.json"), &(json + "\n")).ok()?;
                        publish(
                            &output.join("baseline-sources.json"),
                            &serde_json::to_string(&built.sources).ok()?,
                        )
                        .ok()?;
                        Some(())
                    }
                    Err(error) => {
                        eprintln!("workspace: {} at the base: {error}", design.name);
                        None
                    }
                }
            })
        });
        if written.is_none() {
            let _ = fs::remove_file(output.join("baseline.json"));
            let _ = fs::remove_file(output.join("baseline-sources.json"));
        }
        state.base = base.map(|b| b.commit.clone());
        let compared = written.and(state.base.clone());
        state.changes = self.write_changes(design, compared.as_deref());
        if state.state == "ready" {
            resume::save_comparison(design, reads, &state);
        }
        self.set(design, state);
        self.bump();
    }

    /// Write `changes.json`, every record of the current build that differs
    /// from the baseline, and return them counted.
    fn write_changes(&self, design: &Design, base: Option<&str>) -> Option<Value> {
        let output = &design.output;
        let read = |name: &str| -> Option<Value> {
            serde_json::from_str(&fs::read_to_string(output.join(name)).ok()?).ok()
        };
        // On the first build the comparison is still pending. Don't parse
        // either full graph until there is a baseline to compare with.
        let Some((base, now, then)) =
            base.and_then(|base| Some((base, read("design.json")?, read("baseline.json")?)))
        else {
            let _ = publish(
                &output.join("changes.json"),
                &json!({"base": null, "records": [], "findings": []}).to_string(),
            );
            return None;
        };
        let (records, findings) = changes(&then, &now);
        let count = |change: &str| records.iter().filter(|r| r["change"] == change).count();
        let counted = json!({
            "records": records.len(),
            "added": count("added"),
            "removed": count("removed"),
            "changed": count("changed"),
            "findings": findings.len(),
        });
        publish(
            &output.join("changes.json"),
            &json!({"base": base, "records": records, "findings": findings}).to_string(),
        )
        .ok()?;
        Some(counted)
    }

    /// Keep a design's state, and tell its page: `build-status.json` names
    /// the build and the baseline it is compared with, so the page reads
    /// again whichever changed.
    fn set(&self, design: &Design, state: DesignState) {
        // An identical comparison needs no second copy of the drawing in the viewer.
        let show_comparison = state
            .changes
            .as_ref()
            .is_some_and(|counts| counts["records"] != 0 || counts["findings"] != 0);
        let status = json!({
            "version": 1,
            "state": match state.state {
                "waiting" => "building",
                other => other,
            },
            "revision": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
                .to_string(),
            "error": state.error,
            "graph": state.graph,
            "viewer": state.viewer,
            "baseline": state.base.as_ref().filter(|_| show_comparison),
        });
        let _ = publish(
            &design.output.join("build-status.json"),
            &status.to_string(),
        );
        *design.state.lock().unwrap() = state;
        self.bump();
    }

    /// The workspace as its page reads it.
    fn summary(&self) -> Value {
        let files = self.files.lock().unwrap();
        let libraries = self.libraries.read().unwrap();
        json!({
            "version": 1,
            "revision": self.revision.load(Ordering::SeqCst),
            "project": {"name": self.name, "path": self.project},
            "trouble": *self.trouble.lock().unwrap(),
            "git": self.repo.as_ref().map(|repo| json!({
                "branch": repo.branch(),
                "reference": *self.reference.lock().unwrap(),
                "base": *self.base.lock().unwrap(),
                "files": files.len(),
            })),
            "focus": *self.focus.lock().unwrap(),
            "designs": self.designs().iter().map(|d| {
                let state = d.state.lock().unwrap();
                json!({
                    "name": d.name,
                    "root": d.relative,
                    "instance": state.instance,
                    "empty": state.empty,
                    "state": state.state,
                    "error": state.error,
                    "changes": state.changes,
                    "findings": state.findings,
                    "base": state.base,
                })
            }).collect::<Vec<_>>(),
            "loadingLibraries": libraries.is_none(),
            "libraries": libraries.iter().flatten().map(|l| json!({
                "name": l.name,
                "root": l.explorer.root.strip_prefix(&self.project).unwrap_or(&l.explorer.root),
                "version": l.version.load(Ordering::SeqCst),
            })).collect::<Vec<_>>(),
            "sessions": {"t3": self.sessions.t3, "agent": self.sessions.agent},
        })
    }
}

/// How the current build differs from the baseline: each record by kind
/// and id, `added`, `removed` or `changed` with each field that changed,
/// and each finding whose outcome is not what it was.
fn changes(then: &Value, now: &Value) -> (Vec<Value>, Vec<Value>) {
    let mut records: Vec<Value> = vec![];
    let differences = pf_build::differences(then, now);
    // What each record's attributes became, to tell an aspect that only
    // repeats them (a part's values are its instance's) from one that
    // changed on its own.
    let mut attributes: BTreeMap<(&str, &str), Vec<(&str, &Value)>> = BTreeMap::new();
    for difference in &differences {
        if let pf_build::Difference::Field {
            kind,
            id,
            field,
            new,
            ..
        } = difference
        {
            if let Some(name) = field.strip_prefix("attributes.") {
                attributes.entry((kind, id)).or_default().push((name, new));
            }
        }
    }
    let echoes = |kind: &str, id: &str, field: &str, old: &Value, new: &Value| {
        let (true, Some(mut old)) = (field.starts_with("aspects."), old.as_object().cloned())
        else {
            return false;
        };
        for (name, value) in attributes.get(&(kind, id)).into_iter().flatten() {
            if old.contains_key(*name) {
                old.insert((*name).to_owned(), (*value).clone());
            }
        }
        Value::Object(old) == *new
    };
    for difference in &differences {
        let (kind, id) = match &difference {
            pf_build::Difference::Only { kind, id, .. }
            | pf_build::Difference::Field { kind, id, .. } => (*kind, id.clone()),
        };
        let at = records
            .iter()
            .position(|r| r["kind"] == kind && r["id"] == id.as_str());
        match difference {
            pf_build::Difference::Only { side, .. } => records.push(json!({
                "kind": kind,
                "id": id,
                "change": match side {
                    pf_build::Side::Old => "removed",
                    pf_build::Side::New => "added",
                },
            })),
            pf_build::Difference::Field {
                field, old, new, ..
            } => {
                if echoes(kind, &id, field, old, new) {
                    continue;
                }
                let field = json!({"field": field, "old": shown(old), "new": shown(new)});
                match at {
                    Some(at) => records[at]["fields"].as_array_mut().unwrap().push(field),
                    None => records.push(
                        json!({"kind": kind, "id": id, "change": "changed", "fields": [field]}),
                    ),
                }
            }
        }
    }
    let outcomes = |design: &Value| -> BTreeMap<String, Value> {
        design["derived"]["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f["id"].as_str()?.to_owned(), f.clone())))
            .collect()
    };
    let (before, after) = (outcomes(then), outcomes(now));
    let mut ids: BTreeSet<&String> = before.keys().collect();
    ids.extend(after.keys());
    let findings = ids
        .into_iter()
        .filter_map(|id| {
            let (old, new) = (before.get(id), after.get(id));
            let outcome = |f: Option<&Value>| f.map_or(Value::Null, |f| f["outcome"].clone());
            if outcome(old) == outcome(new) {
                return None;
            }
            let one = new.or(old)?;
            Some(json!({
                "id": id,
                "check": one["check"],
                "message": one["message"],
                "subjects": one["subjects"],
                "before": outcome(old),
                "after": outcome(new),
            }))
        })
        .collect();
    (records, findings)
}

/// A value as the changes list shows it: compact, and cut where it is long.
fn shown(value: &Value) -> Value {
    const LONG: usize = 600;
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null => value.clone(),
        _ => {
            let text = value.to_string();
            if text.len() <= LONG {
                value.clone()
            } else {
                let cut = text
                    .char_indices()
                    .take_while(|(at, _)| *at < LONG)
                    .last()
                    .map_or(0, |(at, c)| at + c.len_utf8());
                Value::String(format!("{}…", &text[..cut]))
            }
        }
    }
}

/// The page of a design that has never built: that it is building, or why
/// it cannot, looked at again until its build replaces it.
fn placeholder(name: &str, text: &str, failed: bool) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let colour = if failed { "#ff6459" } else { "#8a8a8f" };
    format!(
        "<!doctype html><meta charset=utf-8><title>{}</title>\
         <meta http-equiv=refresh content=1>\
         <body style=\"background:#0a0a0b;color:{colour};font:13px/1.5 monospace;padding:24px;white-space:pre-wrap\">{}</body>",
        escape(name),
        escape(text)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unchanged_pins_use_the_local_copy_for_comparison() {
        let dir = std::env::temp_dir().join(format!("pf-comparison-{}", std::process::id()));
        let archive = dir.join("archive");
        fs::create_dir_all(&archive).unwrap();
        let manifest = dir.join("pathfinder.json");
        let project = |rev: &str| {
            json!({"libraries": {
                "parts": {"git": "example", "rev": rev.repeat(40)}, "internal": "local"
            }})
            .to_string()
        };
        fs::write(&manifest, project("a")).unwrap();
        fs::write(
            dir.join("pathfinder.local.json"),
            r#"{"libraries":{"parts":"working","internal":"other"}}"#,
        )
        .unwrap();
        let root = archive.join("plant.star");
        fs::write(archive.join("pathfinder.json"), project("a")).unwrap();
        assert_eq!(
            comparison_libraries(&manifest, &root),
            BTreeMap::from([("parts".to_string(), dir.join("working"))])
        );
        fs::write(archive.join("pathfinder.json"), project("b")).unwrap();
        assert!(comparison_libraries(&manifest, &root).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_change_is_a_record_with_its_fields_and_a_finding_with_its_outcomes() {
        let then = json!({
            "instances": [{"path": "plant/F1", "attributes": {"purpose": "fuse"}}, {"path": "plant/K1"}],
            "derived": {"findings": [{"id": "f1", "check": "rating", "outcome": "fail", "message": "m", "subjects": []}]},
        });
        let now = json!({
            "instances": [{"path": "plant/F1", "attributes": {"purpose": "fuse, 4 A"}}, {"path": "plant/K2"}],
            "derived": {"findings": [{"id": "f1", "check": "rating", "outcome": "pass", "message": "m", "subjects": []}]},
        });
        let (records, findings) = changes(&then, &now);
        assert_eq!(
            records,
            vec![
                json!({"kind": "instance", "id": "plant/F1", "change": "changed",
                       "fields": [{"field": "attributes.purpose", "old": "fuse", "new": "fuse, 4 A"}]}),
                json!({"kind": "instance", "id": "plant/K1", "change": "removed"}),
                json!({"kind": "instance", "id": "plant/K2", "change": "added"}),
            ]
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(
            (
                findings[0]["before"].as_str(),
                findings[0]["after"].as_str()
            ),
            (Some("fail"), Some("pass"))
        );
    }

    #[test]
    fn an_aspect_that_only_repeats_a_changed_attribute_is_not_a_change_of_its_own() {
        let pressure = |bar: u32| json!({"unit": "bar", "value": bar});
        let regulator = |bar: u32, kind: &str| {
            json!({"instances": [{"path": "plant/PR1", "attributes": {"outlet_pressure": pressure(bar)},
                   "aspects": {"part": {"kind": kind, "outlet_pressure": pressure(bar)}}}]})
        };
        let (records, _) = changes(&regulator(4, "valve"), &regulator(6, "valve"));
        assert_eq!(
            records,
            vec![
                json!({"kind": "instance", "id": "plant/PR1", "change": "changed",
                        "fields": [{"field": "attributes.outlet_pressure", "old": pressure(4), "new": pressure(6)}]})
            ]
        );
        // An aspect that changed besides is shown.
        let (records, _) = changes(&regulator(4, "valve"), &regulator(6, "pressure-regulator"));
        let fields: Vec<_> = records[0]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["field"].as_str().unwrap())
            .collect();
        assert_eq!(fields, ["aspects.part", "attributes.outlet_pressure"]);
    }
}
