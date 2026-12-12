//! The conversations a workspace's comments started: each T3 Code thread
//! as T3 has it now, its messages, and a reply sent to it.
//!
//! A comment keeps the thread it was given to (`crate::comments`); this
//! reads how that thread is doing with the `t3` command, so the workspace
//! shows the conversation beside the part it is about and the person
//! answers it there. Asking `t3` costs a process, so what it said is kept
//! for a moment and every page polling in that moment reads the same.

use std::{
    collections::HashMap,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::comments::Refused;

/// How long what `t3` said is read again before it is asked again.
const FRESH: Duration = Duration::from_secs(2);

pub struct Threads {
    project: PathBuf,
    shown: Mutex<HashMap<String, (Instant, Value)>>,
}

impl Threads {
    pub fn new(project: &Path) -> Self {
        Self {
            project: project.to_owned(),
            shown: Mutex::new(HashMap::new()),
        }
    }

    /// One thread and its latest messages, each `{role, text}`.
    pub fn show(&self, thread: &str) -> Result<Value, Refused> {
        checked(thread)?;
        let mut shown = self.shown.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((when, value)) = shown.get(thread) {
            if when.elapsed() < FRESH {
                return Ok(value.clone());
            }
        }
        let text = t3(
            &self.project,
            &["thread", "show", "--json", "--messages", "80", thread],
            None,
        )
        .map_err(|e| Refused::new(502, e))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| Refused::new(502, format!("t3 thread show printed no thread: {e}")))?;
        let value = serde_json::json!({
            "thread": {
                "id": thread,
                "title": value["thread"]["title"],
                "status": value["thread"]["status"],
                "link": value["thread"]["link"],
                "updated": value["thread"]["updatedAt"],
            },
            "messages": value["messages"],
        });
        shown.insert(thread.to_owned(), (Instant::now(), value.clone()));
        Ok(value)
    }

    /// Send `text` to a thread: its next turn, after the one it is on.
    pub fn send(&self, thread: &str, text: &str) -> Result<(), Refused> {
        checked(thread)?;
        let text = text.trim();
        if text.is_empty() {
            return Err(Refused::new(400, "a reply says something"));
        }
        t3(&self.project, &["thread", "send", thread, "-"], Some(text))
            .map_err(|e| Refused::new(502, e))?;
        self.shown
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(thread);
        Ok(())
    }
}

/// T3 uses both plain and namespaced ids. Each segment must be a word,
/// never a command-line flag or a path.
fn checked(thread: &str) -> Result<(), Refused> {
    if thread.split(':').any(|part| {
        part.is_empty()
            || part.starts_with('-')
            || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return Err(Refused::new(400, format!("{thread:?} is not a thread")));
    }
    Ok(())
}

fn t3(folder: &Path, args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("t3")
        .args(args)
        .current_dir(folder)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run t3: {e}"))?;
    if let Some(input) = input {
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(input.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "t3 {} failed: {}",
            args[..2].join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_named_by_its_id_and_never_a_flag() {
        assert!(checked("fe8aca41-61d5-4c2e-a6e0-bf2f7d367acd").is_ok());
        assert!(checked("mcp:fe8aca41-61d5-4c2e-a6e0-bf2f7d367acd").is_ok());
        for bad in [
            "",
            "--json",
            "a b",
            "../x",
            ":abc",
            "mcp:",
            "mcp:-x",
            "mcp:a/b",
            "mcp%3Aabc",
        ] {
            assert!(checked(bad).is_err(), "{bad}");
        }
    }
}
