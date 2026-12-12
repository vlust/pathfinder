use std::{
    collections::{hash_map::DefaultHasher, BTreeMap},
    error::Error,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::{
    baseline, build_against, comments, editor, publish, publish_status, serve, sessions, Watch,
};

// Content hashes detect edits even on filesystems with coarse mtime resolution.
pub(crate) fn snapshot(
    root: &Path,
    output: &Path,
    files: &mut BTreeMap<PathBuf, u64>,
) -> std::io::Result<()> {
    // Descend only through real directories. Resolve the starting root
    // once instead of resolving every ancestor again on every poll.
    let root = root.canonicalize()?;
    snapshot_tree(&root, output, files)
}

fn snapshot_tree(
    root: &Path,
    output: &Path,
    files: &mut BTreeMap<PathBuf, u64>,
) -> std::io::Result<()> {
    if root == output {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            // A package's dependencies hold no sheet, and are many files.
            if name != ".git" && name != "target" && name != "node_modules" {
                snapshot_tree(&path, output, files)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "star")
            || pf_build::READS
                .iter()
                .any(|suffix| path.to_string_lossy().ends_with(suffix))
        {
            let mut hash = DefaultHasher::new();
            // A removed or temporarily unreadable file is a change too.
            fs::read(&path).map_err(|e| e.kind()).hash(&mut hash);
            files.insert(path, hash.finish());
        } else if path
            .extension()
            .is_some_and(|ext| MODELS.iter().any(|model| ext.eq_ignore_ascii_case(model)))
        {
            // A model written again, a part's STEP from its generator, is a
            // change: seen by its size and time, as the build's cache of
            // models keys it, not read on every look.
            let mut hash = DefaultHasher::new();
            fs::metadata(&path)
                .map(|m| (m.len(), m.modified().ok()))
                .map_err(|e| e.kind())
                .hash(&mut hash);
            files.insert(path, hash.finish());
        }
    }
    Ok(())
}

/// The models a solid is read from: a change to one is a change to the build.
const MODELS: [&str; 3] = ["stp", "step", "stl"];

pub fn watch(watch: &Watch) -> Result<(), Box<dyn Error>> {
    let args = &watch.build;
    let root = &args.source.root;
    if root.extension().is_none_or(|ext| ext != "star") {
        return Err("watch requires a .star source".into());
    }
    let root = std::path::absolute(root)?;
    let project = root.parent().unwrap().canonicalize()?;
    let output = std::path::absolute(&args.output)?;
    let output = output.canonicalize().unwrap_or(output);
    // Reject watching into the source directory: excluding output must not hide sources.
    if output == project {
        return Err("watch output must differ from the source directory".into());
    }
    // The standard library `pf` carries cannot change while it runs; one
    // read from disk (`PF_STD`) is watched like the sheets.
    let roots: Vec<_> = std::iter::once(project.to_owned())
        .chain(pf_eval::standard::overridden()?)
        .collect();
    let scan = || -> std::io::Result<_> {
        let mut files = BTreeMap::new();
        let output = output.canonicalize().unwrap_or_else(|_| output.clone());
        for root in &roots {
            snapshot(root, &output, &mut files)?;
        }
        if let Some(manifest) = pf_eval::library_manifest(&root) {
            let local = manifest.with_file_name(pf_eval::sources::LOCAL_MANIFEST);
            for manifest in [manifest, local] {
                let mut hash = DefaultHasher::new();
                fs::read(&manifest)
                    .map_err(|error| error.kind())
                    .hash(&mut hash);
                files.insert(manifest, hash.finish());
            }
        }
        // Invalid manifests still change the snapshot and trigger a build
        // diagnostic. A repaired manifest restores library watching next scan.
        if let Ok(libraries) = pf_eval::library_roots(&root, &Default::default()) {
            for library in libraries.values().filter(|path| path.is_dir()) {
                snapshot(library, &output, &mut files)?;
            }
        }
        Ok(files)
    };
    // Keep the comparison fixed even when --against points at output/design.json.
    let comparison = baseline(args)?;
    let mut previous = scan()?;
    // A viewer read from disk (`PF_VIEWER`) is watched apart from the
    // sheets: when only it changed, the last build's page is written again
    // with it, without building the design, and the page reloads itself.
    let viewer = || {
        pf_build::viewer_files()
            .into_iter()
            .map(|file| {
                let mut hash = DefaultHasher::new();
                fs::read(&file)
                    .map_err(|error| error.kind())
                    .hash(&mut hash);
                (file, hash.finish())
            })
            .collect::<BTreeMap<_, _>>()
    };
    let mut viewed = viewer();
    let mut last = None;
    let rebuild = |last: &mut Option<pf_build::Built>| -> Result<(), Box<dyn Error>> {
        publish_status(&output, "building", None, None)?;
        match build_against(args, comparison.as_ref()) {
            Ok(built) => *last = Some(built),
            Err(error) => {
                publish_status(&output, "failed", Some(&error.to_string()), None)?;
                eprintln!("error: {error}");
            }
        }
        Ok(())
    };
    rebuild(&mut last)?;
    // The viewer polls build-status.json over HTTP, so watching without serving would
    // leave the live preview to a second tool. Losing the port must not cost the
    // rebuild loop, so a failed bind is reported and watching continues.
    if !watch.no_serve {
        let comments = comments::Store::new(
            &root,
            sessions::Sessions {
                t3: watch.t3,
                agent: watch.agent.clone(),
            },
        );
        let editor = editor::Editor::find(watch.editor.as_deref(), &root, &output);
        let local = serve::Local {
            comments: Some(comments),
            editor,
            library: None,
            requests: None,
            relay: Some(Default::default()),
        };
        match serve::serve(&serve::address(&watch.serve), &output, Some(local)) {
            Ok(address) => eprintln!("serving http://{address}/ from {}", output.display()),
            Err(error) => eprintln!("serve disabled: cannot bind {}: {error}", watch.serve),
        }
    }
    let watched: Vec<_> = roots
        .iter()
        .map(|root| root.display().to_string())
        .collect();
    eprintln!(
        "watching {} and declared shared libraries; Ctrl-C to stop",
        watched.join(", ")
    );
    let mut scan_failed = false;
    loop {
        thread::sleep(Duration::from_millis(250));
        match scan() {
            Ok(current) if current != previous || scan_failed => {
                previous = current;
                viewed = viewer();
                rebuild(&mut last)?;
                scan_failed = false;
            }
            Ok(_) => {
                let current = viewer();
                if current != viewed {
                    viewed = current;
                    match &last {
                        Some(built) => {
                            let page = pf_build::render_live_html(built, comparison.as_ref())?;
                            publish(&output.join("index.html"), &page.html)?;
                            publish_status(&output, "ready", None, Some(&page))?;
                            eprintln!("viewer changed: page written again");
                        }
                        None => rebuild(&mut last)?,
                    }
                }
            }
            Err(error) => {
                scan_failed = true;
                publish_status(
                    &output,
                    "failed",
                    Some(&format!("watch scan failed: {error}")),
                    None,
                )?;
                eprintln!("watch scan failed: {error}");
            }
        }
    }
}
