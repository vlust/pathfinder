use std::{
    collections::{hash_map::DefaultHasher, BTreeMap},
    error::Error,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::{baseline, build_against, Build};

// Content hashes detect edits even on filesystems with coarse mtime resolution.
fn snapshot(root: &Path, output: &Path, files: &mut BTreeMap<PathBuf, u64>) -> std::io::Result<()> {
    if root.canonicalize().is_ok_and(|p| p == output) {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name != ".git" && name != "target" {
                snapshot(&path, output, files)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "star") {
            let mut hash = DefaultHasher::new();
            // A removed or temporarily unreadable file is a change too.
            fs::read(&path).map_err(|e| e.kind()).hash(&mut hash);
            files.insert(path, hash.finish());
        }
    }
    Ok(())
}

pub fn watch(args: &Build) -> Result<(), Box<dyn Error>> {
    let root = args
        .source
        .root
        .as_ref()
        .ok_or("watch requires a .star source")?;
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
    let roots = [project.to_owned(), pf_eval::standard_root()];
    let scan = || -> std::io::Result<_> {
        let mut files = BTreeMap::new();
        let output = output.canonicalize().unwrap_or_else(|_| output.clone());
        for root in &roots {
            snapshot(root, &output, &mut files)?;
        }
        Ok(files)
    };
    // Keep the comparison fixed even when --against points at output/design.json.
    let comparison = baseline(args)?;
    let mut previous = scan()?;
    if let Err(error) = build_against(args, comparison.as_ref()) {
        eprintln!("error: {error}");
    }
    eprintln!(
        "watching {} and {}; Ctrl-C to stop",
        project.display(),
        roots[1].display()
    );
    loop {
        thread::sleep(Duration::from_millis(250));
        match scan() {
            Ok(current) if current != previous => {
                previous = current;
                if let Err(error) = build_against(args, comparison.as_ref()) {
                    eprintln!("error: {error}");
                }
            }
            Ok(_) => {}
            Err(error) => eprintln!("watch scan failed: {error}"),
        }
    }
}
