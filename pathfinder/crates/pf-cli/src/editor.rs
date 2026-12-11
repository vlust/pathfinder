//! Opening a file the viewer shows in the reader's own editor, at a line.
//!
//! The viewer names a file the way a load does (`plant.star`,
//! `@hardware/electrical.star`, `@pf/prelude.star`); only the server that
//! built it knows where that is on disk, so `pf watch` opens it. It opens
//! only a file the build kept for the page to show, found through the same
//! roots a load resolves through.
//!
//! The editor is a command: `--editor` (or `PF_EDITOR`) where it is given,
//! with `{file}`, `{line}` and `{column}` in it where it takes them, else
//! `$VISUAL` or `$EDITOR` when that is an editor with a window of its own. A
//! terminal editor started from a server would have no terminal to show in.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::comments::Refused;

/// Editors that open a window, by their program's name: what each is called,
/// and how it takes a file at a line and a column.
const KNOWN: &[(&str, &str, &str)] = &[
    ("zed", "Zed", "{file}:{line}:{column}"),
    ("zeditor", "Zed", "{file}:{line}:{column}"),
    ("code", "VS Code", "--goto {file}:{line}:{column}"),
    ("codium", "VSCodium", "--goto {file}:{line}:{column}"),
    ("cursor", "Cursor", "--goto {file}:{line}:{column}"),
    ("subl", "Sublime Text", "{file}:{line}:{column}"),
];

/// How long an editor's command may take to say it failed. One that is still
/// running after it, waiting for its window to close, has opened the file.
const SETTLE: Duration = Duration::from_secs(3);

pub struct Editor {
    /// The command, with `{file}`, `{line}` and `{column}` in it.
    command: String,
    name: String,
    /// The sheet the build starts from, which the roots are found from.
    root: PathBuf,
    /// Where the build is written, with the files it kept in `sources.json`.
    output: PathBuf,
}

/// Where to open: a file as the viewer names it, a line and a column from 1.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub column: Option<u32>,
}

impl Editor {
    /// The editor `chosen` names, else the one the environment names when it
    /// opens a window, else none.
    pub fn find(chosen: Option<&str>, root: &Path, output: &Path) -> Option<Self> {
        let (command, name) = match chosen.map(str::trim).filter(|c| !c.is_empty()) {
            Some(command) => command_for(command),
            None => ["VISUAL", "EDITOR"]
                .iter()
                .filter_map(|name| std::env::var(name).ok())
                .find_map(|command| known(&command).map(|_| command_for(&command)))?,
        };
        Some(Self {
            command,
            name,
            root: root.to_owned(),
            output: output.to_owned(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Open `at` in the editor, when it names a file the page shows.
    pub fn open(&self, at: &Open) -> Result<(), Refused> {
        let path = self.locate(&at.file)?;
        let command = expand(
            &self.command,
            &path,
            at.line.max(1),
            at.column.unwrap_or(1).max(1),
        );
        let mut child = Command::new("sh")
            .args(["-c", &command])
            .current_dir(self.root.parent().unwrap_or(Path::new("/")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Refused::new(502, format!("cannot start {}: {e}", self.name)))?;
        let stderr = child.stderr.take();
        let (done, settled) = mpsc::channel();
        // Waited for on its own thread, so one that stays open is reaped
        // when it closes rather than left behind.
        thread::spawn(move || {
            let mut said = String::new();
            if let Some(mut stderr) = stderr {
                let _ = std::io::Read::read_to_string(&mut stderr, &mut said);
            }
            let _ = done.send((child.wait(), said));
        });
        match settled.recv_timeout(SETTLE) {
            Ok((Ok(status), said)) if !status.success() => Err(Refused::new(
                502,
                format!("{} could not open it: {}", self.name, said.trim()),
            )),
            Ok((Err(error), _)) => Err(Refused::new(502, error.to_string())),
            _ => Ok(()),
        }
    }

    /// Where on disk the file the viewer names is: one of the files the
    /// build kept for the page, resolved as a load would resolve it.
    fn locate(&self, file: &str) -> Result<PathBuf, Refused> {
        let missing = || Refused::new(404, format!("the page shows no file {file:?}"));
        let kept: serde_json::Value = std::fs::read(self.output.join("sources.json"))
            .ok()
            .and_then(|read| serde_json::from_slice(&read).ok())
            .ok_or_else(missing)?;
        if kept.get(file).is_none() {
            return Err(missing());
        }
        let roots = pf_eval::ModuleRoots {
            project_root: self.root.parent().unwrap_or(Path::new("/")).to_owned(),
            std_root: pf_eval::standard_root().map_err(|e| Refused::new(500, e.to_string()))?,
            libraries: pf_eval::library_roots(&self.root, &Default::default())
                .map_err(|e| Refused::new(500, e.to_string()))?,
        };
        let load = if file.starts_with('@') {
            file.to_owned()
        } else {
            format!("//{file}")
        };
        (roots.resolve(&load, &self.root))
            .ok()
            .filter(|path| path.is_file())
            .ok_or_else(missing)
    }
}

/// The program a command runs, by its name.
fn known(command: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    let program = command.split_whitespace().next()?;
    let program = program.rsplit('/').next()?;
    KNOWN.iter().find(|(name, ..)| *name == program)
}

/// A command with where to open in it, and what to call it. A known editor
/// is told the way it takes a line; any other is given `file:line:column`,
/// the way most take one.
fn command_for(command: &str) -> (String, String) {
    let name = known(command).map_or_else(
        || {
            let program = command.split_whitespace().next().unwrap_or(command);
            program.rsplit('/').next().unwrap_or(program).to_owned()
        },
        |(_, name, _)| (*name).to_owned(),
    );
    if command.contains("{file}") {
        return (command.to_owned(), name);
    }
    let takes = known(command).map_or("{file}:{line}:{column}", |(_, _, takes)| takes);
    (format!("{command} {takes}"), name)
}

fn expand(command: &str, path: &Path, line: u32, column: u32) -> String {
    let quoted = format!("'{}'", path.display().to_string().replace('\'', r"'\''"));
    command
        .replace("{file}", &quoted)
        .replace("{line}", &line.to_string())
        .replace("{column}", &column.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_is_told_where_to_open_the_way_it_takes_it() {
        assert_eq!(
            command_for("zed"),
            ("zed {file}:{line}:{column}".into(), "Zed".into())
        );
        assert_eq!(
            command_for("/usr/bin/code"),
            (
                "/usr/bin/code --goto {file}:{line}:{column}".into(),
                "VS Code".into()
            )
        );
        // An editor nobody listed takes file:line:column, as most do.
        assert_eq!(
            command_for("hx"),
            ("hx {file}:{line}:{column}".into(), "hx".into())
        );
        // A command that says where the file goes is run as written.
        assert_eq!(
            command_for("idea --line {line} {file}"),
            ("idea --line {line} {file}".into(), "idea".into())
        );
        // Only an editor with a window of its own is taken from $EDITOR.
        assert!(known("nvim").is_none());
        assert!(known("zed --wait").is_some());
    }

    #[test]
    fn a_path_is_one_word_to_the_shell() {
        assert_eq!(
            expand(
                "zed {file}:{line}:{column}",
                Path::new("/a b/it's.star"),
                3,
                7
            ),
            r"zed '/a b/it'\''s.star':3:7"
        );
    }
}
