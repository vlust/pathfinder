//! `pf new`: a project to start from, in one command.
//!
//! A new project is a git repository holding a manifest that names one
//! design and one library of its own, a design that builds, and a first
//! commit, so the workspace opened on it next has a commit to show every
//! change against from the first save. The files are those under
//! `crates/pf-cli/template/`, which a test builds as they are.

use std::{error::Error, fs, path::Path};

/// The template's files, by their path in a new project.
const FILES: [(&str, &str); 5] = [
    ("pathfinder.json", include_str!("../../template/pathfinder.json")),
    ("parts/pathfinder.json", include_str!("../../template/parts/pathfinder.json")),
    ("parts/bench.star", include_str!("../../template/parts/bench.star")),
    ("purge-bench/plant.star", include_str!("../../template/purge-bench/plant.star")),
    (
        ".gitignore",
        "# The reader's own working copies of libraries.\npathfinder.local.json\n\
         # What the reader said about a design, and the threads started on it here.\n*.comments.json\n**/out/library.sqlite\n",
    ),
];

/// Write a new project into `dir`, which is empty or not there yet, and
/// commit it where it is not inside a repository already. Says what it did.
pub fn new(dir: &Path) -> Result<String, Box<dyn Error>> {
    if dir.exists() && fs::read_dir(dir)?.next().is_some() {
        return Err(format!(
            "{} is not empty: a project starts in a new folder",
            dir.display()
        )
        .into());
    }
    for (path, text) in FILES {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, text)?;
    }
    if super::git::Repo::find(dir).is_some() {
        return Ok(format!(
            "wrote a project in {}, inside a repository already: commit it there to compare changes with it",
            dir.display()
        ));
    }
    let git = |args: &[&str]| super::git::git(dir, args);
    git(&["init", "--quiet", "--initial-branch=main"])?;
    git(&["add", "-A"])?;
    match git(&[
        "commit",
        "--quiet",
        "-m",
        "A new Pathfinder project: a purge bench and its parts",
    ]) {
        Ok(_) => Ok(format!(
            "wrote and committed a project in {}",
            dir.display()
        )),
        // Most often git does not know who is committing yet.
        Err(error) => Ok(format!(
            "wrote a project in {}, not committed: {error}",
            dir.display()
        )),
    }
}

/// Reserve a new folder before publishing its root in the project manifest.
/// The workspace serializes this read/modify/write across browser tabs.
pub(super) fn design(manifest: &Path, name: &str) -> Result<(), crate::comments::Refused> {
    use crate::comments::Refused;
    use serde_json::{json, Value};
    if !pf_eval::sources::design_name(name) {
        return Err(Refused::new(
            400,
            "Use letters, numbers, hyphens or underscores.",
        ));
    }
    let before = fs::read_to_string(manifest)?;
    pf_eval::sources::designs(manifest).map_err(|error| Refused::new(409, error.message))?;
    pf_eval::sources::read(manifest).map_err(|error| Refused::new(409, error.message))?;
    let mut project: Value = serde_json::from_str(&before)?;
    let designs = project
        .as_object_mut()
        .and_then(|object| {
            object
                .entry("designs")
                .or_insert_with(|| json!({}))
                .as_object_mut()
        })
        .ok_or_else(|| Refused::new(409, "Fix the project manifest before adding a design."))?;
    if designs.contains_key(name) {
        return Err(Refused::new(
            409,
            format!("A design named {name} already exists."),
        ));
    }
    let folder = manifest.parent().unwrap().join(name);
    let root = folder.join("plant.star");
    designs.insert(name.to_owned(), json!(format!("{name}/plant.star")));
    let next = serde_json::to_string_pretty(&project)? + "\n";
    fs::create_dir(&folder).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            Refused::new(409, format!("{name} already exists in this project."))
        } else {
            error.into()
        }
    })?;
    let result = (|| {
        fs::write(&root, format!("\"\"\"{name}\"\"\"\n"))?;
        if fs::read_to_string(manifest)? != before {
            return Err(Refused::new(409, "The project changed. Try again."));
        }
        crate::publish(manifest, &next)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(root);
        let _ = fs::remove_dir(folder);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_design_builds_and_does_not_replace_a_folder_or_design() {
        let dir = std::env::temp_dir().join(format!("pf-add-design-{}", std::process::id()));
        fs::create_dir_all(dir.join("existing")).unwrap();
        let manifest = dir.join("pathfinder.json");
        fs::write(&manifest, r#"{"libraries":{}}"#).unwrap();
        design(&manifest, "desk-1").unwrap();
        let root = &pf_eval::sources::designs(&manifest).unwrap()[0].1;
        pf_build::load(root, Default::default(), &[]).unwrap();
        let before = fs::read_to_string(&manifest).unwrap();
        assert!(before.contains("\"libraries\": {}"));
        for bad in ["desk-1", "existing", "../elsewhere", "", "a/b"] {
            assert!(design(&manifest, bad).is_err());
        }
        assert_eq!(before, fs::read_to_string(&manifest).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_new_project_is_committed_and_its_design_builds() {
        let dir = std::env::temp_dir().join(format!("pf-new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let said = new(&dir).unwrap();
        assert!(said.contains(&dir.display().to_string()), "{said}");
        let designs = pf_eval::sources::designs(&dir.join("pathfinder.json")).unwrap();
        assert_eq!(designs.len(), 1);
        let built = pf_build::load(&designs[0].1, Default::default(), &[]).unwrap();
        assert_eq!(built.design.instances.len(), 9);
        assert!(
            new(&dir).is_err(),
            "a folder with a project in it is not written over"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
