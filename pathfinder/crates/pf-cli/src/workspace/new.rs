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
         # What the reader said about a design, and the threads started on it here.\n*.comments.json\nout/library.sqlite\n",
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

#[cfg(test)]
mod tests {
    use super::*;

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
