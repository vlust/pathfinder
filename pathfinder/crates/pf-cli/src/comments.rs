//! Comments a reader leaves in the live viewer, and the sessions they start.
//!
//! A comment is about one thing the viewer shows: a part, a net, a conductor,
//! a section of a harness, a mounting part, or lines of a sheet. It is kept
//! by what it names, never by where it was drawn, so it still points at the
//! same thing after the sheets change and build again.
//!
//! They are kept beside the root sheet, in `<root>.comments.json`, and only
//! `pf watch` writes them: a page opened from a file or from the published
//! site has no comments. Whether that file is committed is the project's
//! choice; nothing in a build reads it.
//!
//! A comment is worked on in a session: the viewer starts one in T3 Code,
//! where `pf watch --t3` allows it, or hands the reader a command that starts
//! any agent on the comments' prompt from a terminal.

use std::{
    error::Error,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::ValueEnum;
use pf_build::Commit;
use serde::{Deserialize, Serialize};

/// Where a T3 Code thread started from comments works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum T3 {
    /// In the folder `pf watch` watches, so its edits rebuild in the viewer
    /// as they are saved.
    Here,
    /// In a new git worktree from the branch checked out, so threads started
    /// side by side do not edit the same files.
    Worktree,
}

/// How sessions are started from this server's comments.
#[derive(Clone, Debug)]
pub struct Sessions {
    /// T3 Code threads, where enabled.
    pub t3: Option<T3>,
    /// The command a copied command starts, given the prompt as its one
    /// argument: `claude`, `codex`, or anything else that takes one.
    pub agent: String,
}

/// What a comment is about, by what it names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum On {
    /// A part, a module or a cable, by its path. A module is also what a
    /// comment with nothing selected is about: the sheet that is open.
    Instance {
        path: String,
        /// The sheet the instance is written in, where the build kept it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sheet: Option<String>,
    },
    /// A net, by its id, and the name the viewer gives it.
    Net { id: String, label: String },
    /// A built connection, by its id, and its designator.
    Connection { id: String, label: String },
    /// A section of a harness's formboard.
    Section { harness: String, id: String },
    /// Mounting hardware of a layout, which has no instance of its own.
    Mounting {
        scope: String,
        id: String,
        what: String,
    },
    /// Lines of a sheet, as the module at `scope` was built from it, with
    /// the text they held when the comment was written.
    Lines {
        scope: String,
        file: String,
        from: u32,
        to: u32,
        quote: String,
    },
}

impl On {
    /// The thing as a reader names it, for a title and a list.
    fn label(&self) -> String {
        match self {
            On::Instance { path, .. } => path.clone(),
            On::Net { label, .. } | On::Connection { label, .. } => label.clone(),
            On::Section { harness, id } => format!("{harness} section {id}"),
            On::Mounting { what, .. } => what.clone(),
            On::Lines { file, from, to, .. } if from == to => format!("{file}:{from}"),
            On::Lines { file, from, to, .. } => format!("{file}:{from}-{to}"),
        }
    }

    fn check(&self) -> Result<(), String> {
        match self {
            On::Lines { from, to, .. } if *from == 0 || to < from => {
                Err(format!("lines {from} to {to} are not a range of a sheet"))
            }
            _ => Ok(()),
        }
    }

    /// The thing as the prompt names it to an agent, and the text of the
    /// lines a comment on lines quotes.
    fn describe(&self) -> (String, Option<&str>) {
        let quote = match self {
            On::Lines { quote, .. } => Some(quote.as_str()),
            _ => None,
        };
        (self.name(), quote)
    }

    fn name(&self) -> String {
        match self {
            On::Instance {
                path,
                sheet: Some(sheet),
            } => format!("`{path}`, written in `{sheet}`"),
            On::Instance { path, sheet: None } => format!("`{path}`"),
            On::Net { id, label } if id == label => format!("the net `{id}`"),
            On::Net { id, label } => format!("the net {label} (`{id}`)"),
            On::Connection { id, label } => format!("the connection {label} (`{id}`)"),
            On::Section { harness, id } => format!("section `{id}` of the harness `{harness}`"),
            On::Mounting { scope, id, what } => {
                format!("{what} (`{id}`) on the layout of `{scope}`")
            }
            On::Lines {
                scope,
                file,
                from,
                to,
                ..
            } => {
                let lines = if from == to {
                    format!("line {from}")
                } else {
                    format!("lines {from}-{to}")
                };
                format!("`{file}` {lines}, as `{scope}` was built from it")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Written, and not yet given to a session.
    #[default]
    Open,
    /// Given to a session, which may still be working on it.
    Sent,
    /// Dealt with: the reader said so.
    Resolved,
}

/// The session a comment was given to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "via", rename_all = "lowercase", deny_unknown_fields)]
pub enum Session {
    /// A T3 Code thread, and where it is opened.
    T3 {
        thread: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<String>,
    },
    /// A command the reader copied, to start in a terminal.
    Command,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    pub id: u32,
    pub text: String,
    pub on: On,
    #[serde(default)]
    pub state: State,
    /// When it was written, in seconds since the Unix epoch.
    pub created: u64,
    /// The commit the sheets were at when it was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<Commit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Session>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    comments: Vec<Comment>,
}

/// A new comment, as the viewer sends it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct New {
    pub text: String,
    pub on: On,
}

/// A change to a comment: its text, or its state.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub state: Option<State>,
}

/// Comments given to a session, and how it is started.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub comments: Vec<u32>,
    pub via: Via,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    T3,
    Command,
}

/// A request the store refuses, and the HTTP status that says why.
#[derive(Debug)]
pub struct Refused {
    pub status: u16,
    pub message: String,
}

impl Refused {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl<E: Error> From<E> for Refused {
    fn from(error: E) -> Self {
        Self::new(500, error.to_string())
    }
}

/// The comments of one project, read from and written to their file on
/// every request: the file is the truth, and may be edited by hand.
pub struct Store {
    file: PathBuf,
    root: PathBuf,
    project: PathBuf,
    sessions: Sessions,
    lock: Mutex<()>,
}

const MAX_TEXT: usize = 20_000;

impl Store {
    /// The store of the project whose root sheet is `root`, an absolute path.
    pub fn new(root: &Path, sessions: Sessions) -> Self {
        let project = root.parent().unwrap_or(Path::new("/")).to_owned();
        Self {
            file: root.with_extension("comments.json"),
            root: root.to_owned(),
            project,
            sessions,
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> Result<File, Refused> {
        match fs::read_to_string(&self.file) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(File {
                version: 1,
                comments: vec![],
            }),
            Err(error) => Err(error.into()),
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| Refused::new(500, format!("{}: {error}", self.file.display()))),
        }
    }

    fn write(&self, file: &File) -> Result<(), Refused> {
        let text = serde_json::to_string_pretty(file)? + "\n";
        crate::publish(&self.file, &text)?;
        Ok(())
    }

    /// Change the comments under the lock, and write them back.
    fn change<T>(
        &self,
        edit: impl FnOnce(&mut Vec<Comment>) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        let _held = self
            .lock
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut file = self.read()?;
        let out = edit(&mut file.comments)?;
        self.write(&file)?;
        Ok(out)
    }

    /// Every comment, and what the viewer may offer to start.
    pub fn list(&self) -> Result<serde_json::Value, Refused> {
        let file = self.read()?;
        Ok(serde_json::json!({
            "version": 1,
            "file": self.file.file_name().map(|name| name.to_string_lossy()),
            "comments": file.comments,
            "sessions": {"t3": self.sessions.t3, "agent": self.sessions.agent},
        }))
    }

    pub fn add(&self, new: New) -> Result<Comment, Refused> {
        let text = checked_text(&new.text)?;
        new.on
            .check()
            .map_err(|message| Refused::new(400, message))?;
        let commit = pf_build::commit(&self.project);
        self.change(|comments| {
            let comment = Comment {
                id: comments.iter().map(|c| c.id).max().unwrap_or(0) + 1,
                text,
                on: new.on,
                state: State::Open,
                created: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs()),
                commit,
                session: None,
            };
            comments.push(comment.clone());
            Ok(comment)
        })
    }

    pub fn update(&self, id: u32, change: Change) -> Result<Comment, Refused> {
        let text = change.text.as_deref().map(checked_text).transpose()?;
        self.change(|comments| {
            let comment = find(comments, id)?;
            if let Some(text) = text {
                comment.text = text;
            }
            if let Some(state) = change.state {
                comment.state = state;
            }
            Ok(comment.clone())
        })
    }

    pub fn remove(&self, id: u32) -> Result<(), Refused> {
        self.change(|comments| {
            find(comments, id)?;
            comments.retain(|c| c.id != id);
            Ok(())
        })
    }

    /// The prompt a session is started with: what each comment is about and
    /// what it says, and where the project is.
    pub fn prompt(&self, ids: &[u32]) -> Result<String, Refused> {
        let file = self.read()?;
        let chosen = chosen(&file.comments, ids)?;
        Ok(self.prompt_of(&chosen))
    }

    fn prompt_of(&self, comments: &[&Comment]) -> String {
        let root = self.root.file_name().unwrap_or_default().to_string_lossy();
        let mut out = format!(
            "{} from the Pathfinder viewer of `{root}`, in `{}`.\n",
            if comments.len() == 1 {
                "A comment"
            } else {
                "Comments"
            },
            self.project.display()
        );
        let commits: Vec<_> = comments.iter().filter_map(|c| c.commit.as_ref()).collect();
        if let Some(commit) = commits.first() {
            let _ = writeln!(
                out,
                "{} written on commit {}{}.",
                if comments.len() == 1 {
                    "It was"
                } else {
                    "They were"
                },
                commit.id,
                if commits.iter().any(|c| c.modified) {
                    ", with changes not yet committed"
                } else {
                    ""
                }
            );
        }
        let _ = writeln!(
            out,
            "Act on {}: change the sheets where it asks for a change, and answer where it asks a question.",
            if comments.len() == 1 { "it" } else { "each" }
        );
        for (n, comment) in comments.iter().enumerate() {
            let (name, quote) = comment.on.describe();
            let _ = write!(out, "\n{}. On {name}:\n", n + 1);
            if let Some(quote) = quote {
                let _ = writeln!(out, "```\n{quote}\n```");
            }
            for line in comment.text.lines() {
                let _ = writeln!(out, "> {line}");
            }
        }
        out
    }

    /// Give comments to a session. A T3 Code thread is started here, and its
    /// id kept on each comment; a command is returned for the reader to run,
    /// which reads the prompt from `origin`, the address the viewer reached.
    pub fn start(&self, start: Start, origin: &str) -> Result<serde_json::Value, Refused> {
        let file = self.read()?;
        let chosen = chosen(&file.comments, &start.comments)?;
        let (session, reply) = match start.via {
            Via::T3 => {
                let Some(place) = self.sessions.t3 else {
                    return Err(Refused::new(
                        409,
                        "T3 Code sessions are not enabled: start pf watch with --t3 here or --t3 worktree",
                    ));
                };
                let title = match chosen.as_slice() {
                    [one] => format!("Comment on {}", one.on.label()),
                    [first, rest @ ..] => {
                        format!("Comments on {} and {} more", first.on.label(), rest.len())
                    }
                    [] => unreachable!("chosen is never empty"),
                };
                let (thread, link) = self.t3(place, &title, &self.prompt_of(&chosen))?;
                let reply = serde_json::json!({"thread": thread, "link": link});
                (Session::T3 { thread, link }, reply)
            }
            Via::Command => {
                let ids: Vec<_> = start.comments.iter().map(u32::to_string).collect();
                let url = format!("{origin}/comments/prompt?ids={}", ids.join(","));
                let command = format!(
                    "cd {} && {} \"$(curl -fsS {})\"",
                    shell_quote(&self.project.to_string_lossy()),
                    self.sessions.agent,
                    shell_quote(&url)
                );
                (Session::Command, serde_json::json!({"command": command}))
            }
        };
        self.change(|comments| {
            for id in &start.comments {
                let comment = find(comments, *id)?;
                comment.state = State::Sent;
                comment.session = Some(session.clone());
            }
            Ok(())
        })?;
        Ok(reply)
    }

    /// Start a T3 Code thread on `prompt`, and return its id and link.
    fn t3(
        &self,
        place: T3,
        title: &str,
        prompt: &str,
    ) -> Result<(String, Option<String>), Refused> {
        let mut command = Command::new("t3");
        command
            .args(["thread", "start", "--json", "--title", title])
            .current_dir(&self.project);
        if place == T3::Worktree {
            let base = branch(&self.project).ok_or_else(|| {
                Refused::new(
                    409,
                    "a worktree needs the project to be in a git repository",
                )
            })?;
            command.args(["--worktree", &base]);
        }
        command
            .arg(&self.project)
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|error| Refused::new(502, format!("cannot run t3: {error}")))?;
        child
            .stdin
            .take()
            .expect("stdin is piped")
            .write_all(prompt.as_bytes())?;
        let out = child.wait_with_output()?;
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
        // shown is. Without one the comment still names its thread.
        let link = launched["link"].as_str().map(str::to_owned).or_else(|| {
            let shown = Command::new("t3")
                .args(["thread", "show", "--json", "--messages", "0", thread])
                .current_dir(&self.project)
                .stdin(Stdio::null())
                .output()
                .ok()?;
            let shown: serde_json::Value = serde_json::from_slice(&shown.stdout).ok()?;
            shown["thread"]["link"].as_str().map(str::to_owned)
        });
        Ok((thread.to_owned(), link))
    }
}

fn checked_text(text: &str) -> Result<String, Refused> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refused::new(400, "a comment says something"));
    }
    if text.len() > MAX_TEXT {
        return Err(Refused::new(
            400,
            format!("a comment is at most {MAX_TEXT} bytes"),
        ));
    }
    Ok(text.to_owned())
}

fn find(comments: &mut [Comment], id: u32) -> Result<&mut Comment, Refused> {
    comments
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| Refused::new(404, format!("there is no comment {id}")))
}

/// The comments named, in the order named, each once.
fn chosen<'a>(comments: &'a [Comment], ids: &[u32]) -> Result<Vec<&'a Comment>, Refused> {
    if ids.is_empty() {
        return Err(Refused::new(400, "name at least one comment"));
    }
    let mut out: Vec<&Comment> = vec![];
    for id in ids {
        let comment = comments
            .iter()
            .find(|c| c.id == *id)
            .ok_or_else(|| Refused::new(404, format!("there is no comment {id}")))?;
        if !out.iter().any(|c| c.id == *id) {
            out.push(comment);
        }
    }
    Ok(out)
}

/// The branch the project has checked out, or its commit when none is.
fn branch(project: &Path) -> Option<String> {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(project)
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
fn shell_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(dir: &Path) -> Store {
        fs::create_dir_all(dir).unwrap();
        Store::new(
            &dir.join("plant.star"),
            Sessions {
                t3: None,
                agent: "claude".into(),
            },
        )
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pf-comments-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_comment_is_kept_beside_the_root_sheet_by_what_it_names() {
        let dir = temp("kept");
        let store = store(&dir);
        let on = On::Instance {
            path: "plant/CAB-1/K4".into(),
            sheet: Some("cabinet.star".into()),
        };
        let first = store
            .add(New {
                text: "  Use a 4-wire input here.  ".into(),
                on: on.clone(),
            })
            .unwrap();
        assert_eq!(
            (first.id, first.text.as_str(), first.state),
            (1, "Use a 4-wire input here.", State::Open)
        );
        let second = store
            .add(New {
                text: "Why two?".into(),
                on: On::Lines {
                    scope: "plant".into(),
                    file: "plant.star".into(),
                    from: 3,
                    to: 4,
                    quote: "a\nb".into(),
                },
            })
            .unwrap();
        assert_eq!(second.id, 2);
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("plant.comments.json")).unwrap())
                .unwrap();
        assert_eq!(
            saved["comments"][0]["on"],
            serde_json::json!({"kind": "instance", "path": "plant/CAB-1/K4", "sheet": "cabinet.star"})
        );
        store.remove(1).unwrap();
        // An id is never given twice while a later comment holds a higher one.
        assert_eq!(
            store
                .add(New {
                    text: "x".into(),
                    on
                })
                .unwrap()
                .id,
            3
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_empty_comment_and_a_backwards_range_are_refused() {
        let dir = temp("refused");
        let store = store(&dir);
        let on = On::Net {
            id: "plant/net:+24V".into(),
            label: "+24V".into(),
        };
        assert_eq!(
            store
                .add(New {
                    text: " \n".into(),
                    on
                })
                .unwrap_err()
                .status,
            400
        );
        let lines = On::Lines {
            scope: "plant".into(),
            file: "plant.star".into(),
            from: 5,
            to: 4,
            quote: String::new(),
        };
        assert_eq!(
            store
                .add(New {
                    text: "x".into(),
                    on: lines
                })
                .unwrap_err()
                .status,
            400
        );
        assert_eq!(
            store
                .update(
                    9,
                    Change {
                        text: None,
                        state: Some(State::Resolved)
                    }
                )
                .unwrap_err()
                .status,
            404
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_prompt_names_each_thing_and_quotes_what_was_said() {
        let dir = temp("prompt");
        let store = store(&dir);
        for (text, on) in [
            (
                "Rename this.\nIt reads as a relay.",
                On::Connection {
                    id: "plant/connection:W5".into(),
                    label: "W5".into(),
                },
            ),
            (
                "Is this the right gauge?",
                On::Lines {
                    scope: "plant/CAB-1".into(),
                    file: "cabinet.star".into(),
                    from: 12,
                    to: 12,
                    quote: "Wire(size=0.5)".into(),
                },
            ),
        ] {
            store
                .add(New {
                    text: text.into(),
                    on,
                })
                .unwrap();
        }
        let prompt = store.prompt(&[2, 1]).unwrap();
        assert!(
            prompt.starts_with("Comments from the Pathfinder viewer of `plant.star`"),
            "{prompt}"
        );
        let first = prompt.find("1. On `cabinet.star` line 12, as `plant/CAB-1` was built from it:\n```\nWire(size=0.5)\n```\n> Is this the right gauge?").expect(&prompt);
        let second = prompt.find("2. On the connection W5 (`plant/connection:W5`):\n> Rename this.\n> It reads as a relay.").expect(&prompt);
        assert!(first < second);
        assert_eq!(store.prompt(&[]).unwrap_err().status, 400);
        assert_eq!(store.prompt(&[7]).unwrap_err().status, 404);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_copied_command_reads_the_prompt_from_the_server_and_marks_the_comments_sent() {
        let dir = temp("command");
        let store = store(&dir);
        let on = On::Section {
            harness: "plant/W-1".into(),
            id: "S1".into(),
        };
        store
            .add(New {
                text: "Shorter.".into(),
                on,
            })
            .unwrap();
        let reply = store
            .start(
                Start {
                    comments: vec![1],
                    via: Via::Command,
                },
                "http://127.0.0.1:8000",
            )
            .unwrap();
        let project = shell_quote(&dir.to_string_lossy());
        assert_eq!(
            reply["command"],
            format!("cd {project} && claude \"$(curl -fsS 'http://127.0.0.1:8000/comments/prompt?ids=1')\"")
        );
        let listed = store.list().unwrap();
        assert_eq!(listed["comments"][0]["state"], "sent");
        assert_eq!(
            listed["comments"][0]["session"],
            serde_json::json!({"via": "command"})
        );
        // T3 Code is a setting: without it, no thread is started.
        let refused = store
            .start(
                Start {
                    comments: vec![1],
                    via: Via::T3,
                },
                "http://127.0.0.1:8000",
            )
            .unwrap_err();
        assert_eq!(refused.status, 409);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_word_in_single_quotes_keeps_its_own_quotes() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }
}
