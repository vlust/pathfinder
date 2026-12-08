//! The workspace's git: the commit its changes are compared with, the
//! sheets as they were there, what changed since, and committing it.
//!
//! Everything runs the system `git` in the project's folder, so it works on
//! whatever repository the project is in, a subfolder of a larger one too,
//! and with the reader's own configuration.

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde::Serialize;

use crate::comments::Refused;

/// The repository a project is in, from the project's folder.
#[derive(Clone, Debug)]
pub struct Repo {
    /// The project's folder.
    project: PathBuf,
    /// The repository's top folder.
    top: PathBuf,
    /// The project's folder below the top, empty or ending in `/`.
    prefix: String,
}

/// The commit compared with: what the reader chose, the commit it names
/// now, and that commit's subject.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Base {
    pub reference: String,
    pub commit: String,
    pub subject: String,
}

/// One changed file of the project, against the commit compared with.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileChange {
    /// From the project's folder.
    pub path: String,
    /// `added`, `deleted`, `renamed` or `modified`.
    pub status: &'static str,
    /// The path it had, where it was renamed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub additions: usize,
    pub deletions: usize,
    /// Whether git sees it as binary, so it has no lines to show.
    pub binary: bool,
    /// The unified diff of its lines, from its first `@@`.
    pub patch: String,
    /// Whether it is new to git: no commit has it, and nothing staged.
    pub untracked: bool,
}

/// Whether the workspace shows a file among its changes: a sheet, a file a
/// build reads beside one, or the manifest. Code in the same repository
/// (a library's tooling, this tool itself) is not the design's.
pub fn is_design_file(path: &str) -> bool {
    path.ends_with(".star")
        || pf_build::READS.iter().any(|suffix| path.ends_with(suffix))
        || path.ends_with(".wiring.lock.json")
        || Path::new(path)
            .file_name()
            .is_some_and(|name| name == "pathfinder.json")
}

impl Repo {
    /// The repository `project` is in, if it is in one.
    pub fn find(project: &Path) -> Option<Self> {
        let top = git(project, &["rev-parse", "--show-toplevel"]).ok()?;
        let prefix = git(project, &["rev-parse", "--show-prefix"]).ok()?;
        Some(Self {
            project: project.to_owned(),
            top: PathBuf::from(top),
            prefix,
        })
    }

    /// The project's folder below the repository's top, as `git archive`
    /// lays it out.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The branch checked out, if one is.
    pub fn branch(&self) -> Option<String> {
        git(
            &self.project,
            &["symbolic-ref", "--quiet", "--short", "HEAD"],
        )
        .ok()
    }

    /// The commit `reference` names now, and its subject.
    pub fn resolve(&self, reference: &str) -> Option<Base> {
        let line = git(
            &self.project,
            &["log", "-1", "--format=%H%x09%s", reference, "--"],
        )
        .ok()?;
        let (commit, subject) = line.split_once('\t')?;
        Some(Base {
            reference: reference.to_owned(),
            commit: commit.to_owned(),
            subject: subject.to_owned(),
        })
    }

    /// The whole tree of `commit`, written into `into` unless it is there:
    /// what the designs are built from to be compared with.
    pub fn extract(&self, commit: &str, into: &Path) -> Result<(), String> {
        if into.is_dir() {
            return Ok(());
        }
        let parent = into.parent().ok_or("no folder to extract into")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let partial = parent.join(format!(".{commit}.{}", std::process::id()));
        let _ = fs::remove_dir_all(&partial);
        fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
        let mut archive = Command::new("git")
            .arg("-C")
            .arg(&self.top)
            .args(["archive", "--format=tar", commit])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let unpacked = Command::new("tar")
            .arg("-x")
            .arg("-C")
            .arg(&partial)
            .stdin(archive.stdout.take().expect("piped"))
            .output()
            .map_err(|e| format!("cannot run tar: {e}"))?;
        let archived = archive.wait_with_output().map_err(|e| e.to_string())?;
        if !archived.status.success() || !unpacked.status.success() {
            let _ = fs::remove_dir_all(&partial);
            return Err(format!(
                "cannot read {commit}: {}{}",
                String::from_utf8_lossy(&archived.stderr).trim(),
                String::from_utf8_lossy(&unpacked.stderr).trim()
            ));
        }
        fs::rename(&partial, into).map_err(|e| e.to_string())
    }

    /// Every design file of the project that differs from `commit`, in the
    /// working tree: committed or not, staged or not, and new files too.
    pub fn changes(&self, commit: &str) -> Result<Vec<FileChange>, String> {
        let patch = git(
            &self.project,
            &[
                "diff",
                "--no-color",
                "--no-ext-diff",
                // Whatever prefixes the reader's configuration asks for.
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--relative",
                "--find-renames",
                "-U3",
                commit,
                "--",
                ".",
            ],
        )?;
        let mut files: Vec<FileChange> = split(&patch)
            .into_iter()
            .filter(|file| is_design_file(&file.path))
            .collect();
        let untracked = git(
            &self.project,
            &["ls-files", "--others", "--exclude-standard", "--", "."],
        )?;
        for path in untracked.lines().filter(|path| is_design_file(path)) {
            let bytes = fs::read(self.project.join(path)).unwrap_or_default();
            files.push(new_file(path, &bytes));
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// The branches, newest first, and the latest commits of the one checked
    /// out: what a reader may compare with.
    pub fn references(&self) -> serde_json::Value {
        let rows = |args: &[&str]| -> Vec<serde_json::Value> {
            git(&self.project, args)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| {
                    let mut parts = line.splitn(4, '\t');
                    Some(serde_json::json!({
                        "name": parts.next()?,
                        "commit": parts.next()?,
                        "when": parts.next()?,
                        "subject": parts.next().unwrap_or_default(),
                    }))
                })
                .collect()
        };
        serde_json::json!({
            "branch": self.branch(),
            "branches": rows(&[
                "for-each-ref",
                "--sort=-committerdate",
                "--count=30",
                "--format=%(refname:short)%09%(objectname:short)%09%(committerdate:relative)%09%(subject)",
                "refs/heads",
                "refs/remotes",
            ]),
            "commits": rows(&["log", "-n", "25", "--format=%h%x09%h%x09%cr%x09%s", "HEAD", "--"]),
        })
    }

    /// Commit exactly `files`, from the project's folder, as they are in the
    /// working tree, with `message`; what else is staged stays staged.
    pub fn commit(&self, message: &str, files: &[String]) -> Result<String, Refused> {
        let message = message.trim();
        if message.is_empty() {
            return Err(Refused::new(400, "a commit says what it changes"));
        }
        if files.is_empty() {
            return Err(Refused::new(400, "there is nothing to commit"));
        }
        for file in files {
            checked(file)?;
        }
        let mut add = vec!["add", "-A", "--"];
        add.extend(files.iter().map(String::as_str));
        git(&self.project, &add).map_err(|e| Refused::new(409, e))?;
        let mut commit = vec!["commit", "--quiet", "-F", "-", "--"];
        commit.extend(files.iter().map(String::as_str));
        git_with_input(&self.project, &commit, message).map_err(|e| Refused::new(409, e))?;
        git(&self.project, &["rev-parse", "--short=12", "HEAD"]).map_err(|e| Refused::new(500, e))
    }

    /// Put `file` back as the last commit has it; one no commit has is
    /// removed.
    pub fn discard(&self, file: &str) -> Result<(), Refused> {
        checked(file)?;
        let committed = git(
            &self.project,
            &["cat-file", "-e", &format!("HEAD:./{file}")],
        )
        .is_ok();
        if committed {
            git(
                &self.project,
                &[
                    "restore",
                    "--source=HEAD",
                    "--staged",
                    "--worktree",
                    "--",
                    file,
                ],
            )
            .map_err(|e| Refused::new(409, e))?;
        } else {
            let _ = git(
                &self.project,
                &["rm", "--cached", "--quiet", "-f", "--", file],
            );
            let path = self.project.join(file);
            if path.is_file() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// A path the reader names, from the project's folder: never one that
/// climbs out of it, and never a design file it does not show.
fn checked(file: &str) -> Result<(), Refused> {
    let path = Path::new(file);
    if file.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        || file.starts_with('-')
    {
        return Err(Refused::new(
            400,
            format!("{file:?} is not a file of the project"),
        ));
    }
    if !is_design_file(file) {
        return Err(Refused::new(400, format!("{file} is not a design file")));
    }
    Ok(())
}

/// A file no commit has, as a diff that adds each of its lines.
fn new_file(path: &str, bytes: &[u8]) -> FileChange {
    let binary = bytes.contains(&0);
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = if binary {
        vec![]
    } else {
        text.lines().collect()
    };
    let mut patch = String::new();
    if !lines.is_empty() {
        patch.push_str(&format!("@@ -0,0 +1,{} @@\n", lines.len()));
        for line in &lines {
            patch.push('+');
            patch.push_str(line);
            patch.push('\n');
        }
    }
    FileChange {
        path: path.to_owned(),
        status: "added",
        from: None,
        additions: lines.len(),
        deletions: 0,
        binary,
        patch,
        untracked: true,
    }
}

/// A `git diff` cut into its files.
fn split(diff: &str) -> Vec<FileChange> {
    let mut files = vec![];
    for chunk in diff.split("\ndiff --git ").filter(|c| !c.trim().is_empty()) {
        let chunk = chunk.strip_prefix("diff --git ").unwrap_or(chunk);
        let (head, patch) = match chunk.find("\n@@") {
            Some(at) => (&chunk[..at], &chunk[at + 1..]),
            None => (chunk, ""),
        };
        let mut status = "modified";
        let (mut path, mut from) = (None, None);
        for line in head.lines() {
            if line.starts_with("new file mode") {
                status = "added";
            } else if line.starts_with("deleted file mode") {
                status = "deleted";
            } else if let Some(old) = line.strip_prefix("rename from ") {
                status = "renamed";
                from = Some(old.to_owned());
            } else if let Some(new) = line.strip_prefix("rename to ") {
                path = Some(new.to_owned());
            } else if let Some(new) = line.strip_prefix("+++ b/") {
                path = Some(new.to_owned());
            } else if let Some(old) = line.strip_prefix("--- a/") {
                path.get_or_insert_with(|| old.to_owned());
            }
        }
        // A binary file, or a rename alone, names its paths only on the
        // first line: `a/<path> b/<path>`.
        let path = path.or_else(|| {
            let first = head.lines().next()?;
            let half = first.len() / 2;
            first.get(half + 1..)?.strip_prefix("b/").map(str::to_owned)
        });
        let Some(path) = path else { continue };
        let patch = patch.trim_end_matches('\n').to_owned();
        let count = |sign: char, other: &str| {
            patch
                .lines()
                .filter(|l| l.starts_with(sign) && !l.starts_with(other))
                .count()
        };
        files.push(FileChange {
            additions: count('+', "+++"),
            deletions: count('-', "---"),
            binary: head.contains("Binary files"),
            path,
            status,
            from,
            patch: if patch.is_empty() {
                patch
            } else {
                patch + "\n"
            },
            untracked: false,
        });
    }
    files
}

/// `git` in `folder`, its output trimmed, or what it said when it failed.
pub fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

fn git_with_input(folder: &Path, args: &[&str], input: &str) -> Result<String, String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))?;
    child
        .stdin
        .take()
        .expect("piped")
        .write_all(input.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> (PathBuf, Repo) {
        let dir = std::env::temp_dir().join(format!("pf-git-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let project = dir.join("rig");
        fs::create_dir_all(&project).unwrap();
        for args in [
            &["init", "--quiet", "--initial-branch=main"][..],
            &["config", "user.email", "test@example.com"],
            &["config", "user.name", "Test"],
        ] {
            git(&dir, args).unwrap();
        }
        fs::write(project.join("plant.star"), "a = 1\nb = 2\nc = 3\n").unwrap();
        fs::write(project.join("notes.txt"), "not a sheet\n").unwrap();
        git(&dir, &["add", "-A"]).unwrap();
        git(&dir, &["commit", "--quiet", "-m", "First"]).unwrap();
        (dir, Repo::find(&project).unwrap())
    }

    #[test]
    fn a_change_is_each_design_file_that_differs_from_the_commit() {
        let (dir, repo) = repo("changes");
        assert_eq!(repo.prefix(), "rig/");
        let base = repo.resolve("HEAD").unwrap();
        assert_eq!(base.subject, "First");
        fs::write(dir.join("rig/plant.star"), "a = 1\nb = 20\nc = 3\n").unwrap();
        fs::write(dir.join("rig/notes.txt"), "still not a sheet\n").unwrap();
        fs::write(dir.join("rig/cabinet.star"), "x = 1\n").unwrap();
        let changes = repo.changes(&base.commit).unwrap();
        let shown: Vec<_> = changes
            .iter()
            .map(|c| (c.path.as_str(), c.status, c.additions, c.deletions))
            .collect();
        assert_eq!(
            shown,
            [
                ("cabinet.star", "added", 1, 0),
                ("plant.star", "modified", 1, 1)
            ]
        );
        assert!(changes[1]
            .patch
            .starts_with("@@ -1,3 +1,3 @@\n a = 1\n-b = 2\n+b = 20\n"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_commit_takes_only_the_files_named_and_discard_puts_one_back() {
        let (dir, repo) = repo("commit");
        fs::write(dir.join("rig/plant.star"), "a = 10\n").unwrap();
        fs::write(dir.join("rig/cabinet.star"), "x = 1\n").unwrap();
        fs::write(dir.join("rig/strip.star"), "y = 1\n").unwrap();
        repo.commit(
            "Cabinet and plant",
            &["plant.star".into(), "cabinet.star".into()],
        )
        .unwrap();
        let base = repo.resolve("HEAD").unwrap();
        assert_eq!(base.subject, "Cabinet and plant");
        let left: Vec<_> = repo
            .changes(&base.commit)
            .unwrap()
            .into_iter()
            .map(|c| c.path)
            .collect();
        assert_eq!(left, ["strip.star"]);
        repo.discard("strip.star").unwrap();
        fs::write(dir.join("rig/plant.star"), "a = 11\n").unwrap();
        repo.discard("plant.star").unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("rig/plant.star")).unwrap(),
            "a = 10\n"
        );
        assert!(repo.changes(&base.commit).unwrap().is_empty());
        assert!(repo.discard("../outside.star").is_err());
        assert!(repo.commit("x", &["notes.txt".into()]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_commit_is_extracted_whole_to_be_built_again() {
        let (dir, repo) = repo("extract");
        let base = repo.resolve("HEAD").unwrap();
        fs::write(dir.join("rig/plant.star"), "changed\n").unwrap();
        let into = dir.join("trees").join(&base.commit);
        repo.extract(&base.commit, &into).unwrap();
        assert_eq!(
            fs::read_to_string(into.join("rig/plant.star")).unwrap(),
            "a = 1\nb = 2\nc = 3\n"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
