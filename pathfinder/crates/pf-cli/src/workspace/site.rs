//! What the workspace serves: its page, each design's and each library's
//! mount, and its own API under `/workspace`.
//!
//! - `GET /workspace/state`: the project, each design's and library's
//!   state, the commit changes are compared with, and `revision`, raised by
//!   every change, so the page asks for the rest only when it moved.
//! - `GET /workspace/changes`: the design files that differ, with their
//!   lines, and per design the records that differ (`changes.json`).
//! - `GET /workspace/references`: the branches and commits to compare with;
//!   `POST /workspace/base {reference}` chooses one.
//! - `POST /workspace/commit {message, files}`: commit those files.
//! - `POST /workspace/discard {file}`: put one back as the last commit has it.
//! - `POST /workspace/focus {design}`: the design in front of the person,
//!   which `/agent` relays to.
//! - `GET /workspace/threads`: every design's comments and the threads they
//!   started, as T3 has them; `GET /workspace/threads/<id>` one with its
//!   messages; `POST /workspace/threads/<id> {text}` a reply.
//! - `POST /workspace/ask {design, on, text, via}`: a comment, given to a
//!   new session at once: a question about a part starts its thread.
//! - `POST /workspace/start {design, comments, via}`: a session for comments
//!   already written; `POST /workspace/comments/<design>/<id>` changes one,
//!   `DELETE` removes it.

use std::sync::{atomic::Ordering, Arc};

use serde::Deserialize;
use serde_json::{json, Value};

use super::Workspace;
use crate::{
    comments::{self, Refused},
    serve::{self, body, Answer, Mount, Request, Site},
    sessions::Via,
};

impl Site for Workspace {
    fn mount<'a>(&self, path: &'a str) -> Option<(Arc<Mount>, &'a str)> {
        // `/designs/<name>/<file>`: the mount of `<name>`, and `/<file>`.
        let (kind, named) = path.strip_prefix('/')?.split_once('/')?;
        let (name, below) = named.find('/').map_or((named, ""), |at| named.split_at(at));
        match kind {
            "designs" => Some((self.design(name)?.mount.clone(), below)),
            "libraries" => Some((
                self.libraries()
                    .into_iter()
                    .find(|l| l.name == name)?
                    .mount
                    .clone(),
                below,
            )),
            _ => None,
        }
    }

    fn claims(&self, path: &str) -> bool {
        path == "/"
            || path == "/index.html"
            || path == "/workspace"
            || path.starts_with("/workspace/")
            || path == "/agent"
            || path.starts_with("/agent/")
    }

    fn answer(&self, request: &Request, path: &str) -> Answer {
        if path == "/" || path == "/index.html" {
            return Ok((
                "text/html; charset=utf-8",
                pf_build::render_workspace().into_bytes(),
            ));
        }
        if path == "/agent" || path.starts_with("/agent/") {
            let focus = self.focus.lock().unwrap().clone();
            let design = focus
                .and_then(|name| self.design(&name))
                .ok_or_else(|| Refused::new(404, "no design is open in the workspace"))?;
            let relay = design.mount.local.as_ref().and_then(|l| l.relay.as_ref());
            return serve::relayed(
                relay.ok_or_else(|| Refused::new(404, "this design relays no agent"))?,
                request,
                path,
            );
        }
        let rest = path
            .trim_start_matches("/workspace")
            .trim_start_matches('/');
        let mut parts = rest.split('/');
        match (request.method.as_str(), parts.next().unwrap_or_default()) {
            ("GET" | "HEAD", "state") => serve::json(self.summary()),
            ("GET" | "HEAD", "changes") => serve::json(self.changes_answer()),
            ("GET" | "HEAD", "references") => serve::json(
                self.repo
                    .as_ref()
                    .map_or(Value::Null, |repo| repo.references()),
            ),
            ("POST", "base") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Base {
                    reference: String,
                }
                let reference = body::<Base>(request)?.reference;
                let repo = self.repo.as_ref().ok_or_else(not_git)?;
                let base = repo
                    .resolve(&reference)
                    .ok_or_else(|| Refused::new(404, format!("{reference} names no commit")))?;
                *self.reference.lock().unwrap() = reference;
                self.wake.store(true, Ordering::SeqCst);
                self.bump();
                serve::json(json!({"base": base}))
            }
            ("POST", "commit") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Commit {
                    message: String,
                    files: Vec<String>,
                }
                let commit: Commit = body(request)?;
                let repo = self.repo.as_ref().ok_or_else(not_git)?;
                let id = repo.commit(&commit.message, &commit.files)?;
                self.wake.store(true, Ordering::SeqCst);
                self.refresh_files();
                serve::json(json!({"commit": id}))
            }
            ("POST", "discard") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Discard {
                    file: String,
                }
                let file = body::<Discard>(request)?.file;
                self.repo.as_ref().ok_or_else(not_git)?.discard(&file)?;
                self.refresh_files();
                serve::json(json!({"discarded": file}))
            }
            ("POST", "focus") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Focus {
                    design: String,
                }
                let name = body::<Focus>(request)?.design;
                if self.design(&name).is_none() {
                    return Err(Refused::new(404, format!("there is no design {name}")));
                }
                *self.focus.lock().unwrap() = Some(name);
                self.bump();
                serve::json(json!({"ok": true}))
            }
            ("GET" | "HEAD", "threads") => match parts.next() {
                None | Some("") => serve::json(self.threads_answer()?),
                Some(thread) => serve::json(self.threads.show(thread)?),
            },
            ("POST", "threads") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Reply {
                    text: String,
                }
                let thread = parts.next().unwrap_or_default();
                self.threads.send(thread, &body::<Reply>(request)?.text)?;
                serve::json(json!({"sent": thread}))
            }
            ("POST", "ask") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Ask {
                    design: String,
                    text: String,
                    on: comments::On,
                    via: Via,
                }
                let ask: Ask = body(request)?;
                let mount = self.store(&ask.design)?;
                let store = comments_of(&mount)?;
                let comment = store.add(comments::New {
                    text: ask.text,
                    on: ask.on,
                })?;
                let session = store.start(
                    comments::Start {
                        comments: vec![comment.id],
                        via: ask.via,
                    },
                    &origin(request, &ask.design),
                )?;
                self.bump();
                serve::json(json!({"comment": comment.id, "session": session}))
            }
            ("POST", "start") => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Start {
                    design: String,
                    comments: Vec<u32>,
                    via: Via,
                }
                let start: Start = body(request)?;
                let mount = self.store(&start.design)?;
                let session = comments_of(&mount)?.start(
                    comments::Start {
                        comments: start.comments,
                        via: start.via,
                    },
                    &origin(request, &start.design),
                )?;
                self.bump();
                serve::json(json!({"session": session}))
            }
            (method @ ("POST" | "DELETE"), "comments") => {
                let design = parts.next().unwrap_or_default();
                let id: u32 = (parts.next().unwrap_or_default())
                    .parse()
                    .map_err(|_| Refused::new(404, format!("there is no {path}")))?;
                let mount = self.store(design)?;
                let store = comments_of(&mount)?;
                let answer = if method == "DELETE" {
                    store.remove(id)?;
                    json!({"removed": id})
                } else {
                    serde_json::to_value(store.update(id, body(request)?)?)?
                };
                self.bump();
                serve::json(answer)
            }
            (method, _) => Err(Refused::new(405, format!("{method} {path} is not served"))),
        }
    }
}

fn comments_of(mount: &Mount) -> Result<&comments::Store, Refused> {
    mount
        .local
        .as_ref()
        .and_then(|local| local.comments.as_ref())
        .ok_or_else(|| Refused::new(404, "this design keeps no comments"))
}

fn not_git() -> Refused {
    Refused::new(409, "the project is not in a git repository: `git init` it")
}

/// Where a design's own requests are reached, for a command that reads a
/// prompt back.
fn origin(request: &Request, design: &str) -> String {
    format!(
        "http://{}/designs/{design}",
        request.host.as_deref().unwrap_or_default()
    )
}

impl Workspace {
    /// The mount of a design that keeps comments: its store is
    /// `comments_of` it.
    fn store(&self, design: &str) -> Result<Arc<Mount>, Refused> {
        let design = self
            .design(design)
            .ok_or_else(|| Refused::new(404, format!("there is no design {design}")))?;
        comments_of(&design.mount)?;
        Ok(design.mount.clone())
    }

    /// The design files that differ, and each design's records that do.
    fn changes_answer(&self) -> Value {
        let designs: serde_json::Map<String, Value> = self
            .designs()
            .iter()
            .map(|design| {
                let read = std::fs::read_to_string(design.output.join("changes.json"))
                    .ok()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                    .unwrap_or(Value::Null);
                (design.name.clone(), read)
            })
            .collect();
        let folders: Vec<(String, String)> = self
            .designs()
            .iter()
            .map(|d| {
                let folder = std::path::Path::new(&d.relative)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (d.name.clone(), folder)
            })
            .collect();
        json!({
            "base": *self.base.lock().unwrap(),
            "reference": *self.reference.lock().unwrap(),
            "files": *self.files.lock().unwrap(),
            "designs": designs,
            // Which design a file is a sheet of: the folder its root is in.
            "folders": folders.into_iter().map(|(name, folder)| json!({"design": name, "folder": folder})).collect::<Vec<_>>(),
        })
    }

    /// Every design's comments, newest first, each with its design and what
    /// it is about by name, and the threads T3 has of this project.
    fn threads_answer(&self) -> Result<Value, Refused> {
        let mut all: Vec<Value> = vec![];
        for design in self.designs() {
            let Some(store) = design
                .mount
                .local
                .as_ref()
                .and_then(|l| l.comments.as_ref())
            else {
                continue;
            };
            let listed = store.list()?;
            for comment in listed["comments"].as_array().into_iter().flatten() {
                let mut comment = comment.clone();
                let label = serde_json::from_value::<comments::On>(comment["on"].clone())
                    .map(|on| on.label())
                    .unwrap_or_default();
                comment["design"] = json!(design.name);
                comment["label"] = json!(label);
                all.push(comment);
            }
        }
        all.sort_by(|a, b| b["created"].as_u64().cmp(&a["created"].as_u64()));
        let has_t3 = self.sessions.t3.is_some();
        Ok(json!({
            "comments": all,
            "threads": if has_t3 { self.threads.list() } else { json!({}) },
            "sessions": {"t3": self.sessions.t3, "agent": self.sessions.agent},
        }))
    }
}
