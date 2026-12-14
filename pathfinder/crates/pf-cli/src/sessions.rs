//! Sessions a page on this machine starts: a T3 Code thread, or a command
//! the reader copies to start any agent from a terminal.
//!
//! Both the viewer's comments and the library explorer's requests start
//! them, in the same two ways, so how is written once here: the thread is
//! started with `t3 thread start`, in the folder the page serves or in a new
//! git worktree of it, and reads its prompt from standard input; a copied
//! command starts the agent in that folder on the prompt it reads back from
//! the page's server.
use std::{
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::comments::Refused;

/// Where a T3 Code thread a page starts works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum T3 {
    /// In the folder the page serves, so its edits show there as they are
    /// saved.
    Here,
    /// In a new git worktree from the branch checked out, so threads started
    /// side by side do not edit the same files.
    Worktree,
}

/// Discover the executable without starting the T3 runtime on the way to
/// opening a workspace. Starting a thread still reports any launch error.
#[cfg(unix)]
pub fn t3_installed() -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            dir.join("t3")
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    })
}

#[cfg(not(unix))]
pub fn t3_installed() -> bool {
    Command::new("t3")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// How a page's server starts sessions.
#[derive(Clone, Debug)]
pub struct Sessions {
    /// T3 Code threads, where enabled.
    pub t3: Option<T3>,
    /// The command a copied command starts, given the prompt as its one
    /// argument: `claude`, `codex`, or anything else that takes one.
    pub agent: String,
}

/// The session something a reader wrote was given to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "via", rename_all = "lowercase", deny_unknown_fields)]
pub enum Session {
    /// A T3 Code thread, and where it is opened.
    T3 {
        thread: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        link: Option<String>,
    },
    /// A command the reader copied, to start in a terminal.
    Command,
}

/// How the reader asked for a session to be started.
#[derive(Clone, Copy, Deserialize, ts_rs::TS)]
#[ts(rename = "SessionVia")]
#[serde(rename_all = "lowercase")]
pub enum Via {
    T3,
    Command,
}

/// Start a T3 Code thread titled `title` on `prompt`, working in `folder`
/// or a new worktree of it, and return its id and its link when T3 gives one.
pub fn start_t3(
    place: T3,
    folder: &Path,
    title: &str,
    prompt: &str,
) -> Result<(String, Option<String>), Refused> {
    let mut command = Command::new("t3");
    command
        .args(["thread", "start", "--json", "--title", title])
        .current_dir(folder);
    if place == T3::Worktree {
        let base = branch(folder).ok_or_else(|| {
            Refused::new(409, "a worktree needs the folder to be in a git repository")
        })?;
        command.args(["--worktree", &base]);
    }
    command
        .arg(folder)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut start = || -> Result<_, Refused> {
        let mut child = command
            .spawn()
            .map_err(|error| Refused::new(502, format!("cannot run t3: {error}")))?;
        // T3 may refuse the folder before it reads stdin. Collect its error
        // even when writing a long prompt then encounters a closed pipe.
        let written = child
            .stdin
            .take()
            .expect("stdin is piped")
            .write_all(prompt.as_bytes());
        let out = child.wait_with_output()?;
        if out.status.success() {
            written?;
        }
        Ok(out)
    };
    let mut out = start()?;
    // A folder created by pf new may never have been opened in T3. Register
    // it only on an explicit first send, and only retry a known rejection
    // before thread creation. Retrying an ambiguous failure could send twice.
    if !out.status.success()
        && String::from_utf8_lossy(&out.stderr)
            .trim()
            .starts_with(&format!(
                "No T3 Code project matches '{}'.",
                folder.display()
            ))
    {
        let added = Command::new("t3")
            .args(["project", "add"])
            .arg(folder)
            .current_dir(folder)
            .output()?;
        if !added.status.success() {
            return Err(Refused::new(
                502,
                format!(
                    "Could not add {} to T3 Code: {}",
                    folder.display(),
                    String::from_utf8_lossy(&added.stderr).trim()
                ),
            ));
        }
        out = start()?;
    }
    if !out.status.success() {
        return Err(Refused::new(
            502,
            format!(
                "t3 thread start failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    let launched: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|error| {
        Refused::new(502, format!("t3 thread start printed no thread: {error}"))
    })?;
    let thread = launched["threadId"]
        .as_str()
        .ok_or_else(|| Refused::new(502, "t3 thread start printed no thread id"))?;
    // A thread just launched is not yet given its link; the thread as
    // shown is. Without one the page still names its thread.
    let link = launched["link"].as_str().map(str::to_owned).or_else(|| {
        let shown = Command::new("t3")
            .args(["thread", "show", "--json", "--messages", "0", thread])
            .current_dir(folder)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        let shown: serde_json::Value = serde_json::from_slice(&shown.stdout).ok()?;
        shown["thread"]["link"].as_str().map(str::to_owned)
    });
    Ok((thread.to_owned(), link))
}

/// The command that starts `agent` in `folder` on the prompt at `url`.
pub fn command(folder: &Path, agent: &str, url: &str) -> String {
    format!(
        "cd {} && {agent} \"$(curl -fsS {})\"",
        shell_quote(&folder.to_string_lossy()),
        shell_quote(url)
    )
}

/// The branch a folder has checked out, or its commit when none is.
fn branch(folder: &Path) -> Option<String> {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    git(&["symbolic-ref", "--quiet", "--short", "HEAD"]).or_else(|| git(&["rev-parse", "HEAD"]))
}

/// A word for a POSIX shell, in single quotes.
pub fn shell_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_in_single_quotes_keeps_its_own_quotes() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }
}
