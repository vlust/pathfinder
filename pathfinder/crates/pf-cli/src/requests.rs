//! What a reader asks of a library from its explorer, and the sessions that
//! do it: a part to add, from what they paste (a link, a part number, notes),
//! or a part of the library to repair.
//!
//! Each request is started at once as a session, a T3 Code thread where
//! `pf library serve --t3` allows it or a command the reader copies, and the
//! prompt names the `adding-parts` skill, which says how a part enters a
//! library. Requests are kept, with the thread each was given to, in
//! `requests.json` in the library's directory, as comments are kept beside
//! a sheet; whether that file is committed is the library's choice.
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    comments::Refused,
    sessions::{self, Session, Sessions, Via},
};

/// A type of the library, by the file that defines it and its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "LibraryTypeRef")]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub file: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u32,
    /// What the reader wrote or pasted.
    pub text: String,
    /// The part to repair; none for a part to add.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repair: Option<Part>,
    /// When it was asked, in seconds since the Unix epoch.
    #[ts(type = "number")]
    pub created: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub session: Option<Session>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    requests: Vec<Request>,
}

/// A request as the explorer sends it, and how its session is started.
#[derive(Deserialize, ts_rs::TS)]
#[ts(rename = "NewRequest")]
#[serde(deny_unknown_fields)]
pub struct New {
    #[serde(default)]
    #[ts(optional, as = "Option<_>")]
    pub text: String,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub repair: Option<Part>,
    pub via: Via,
}

const MAX_TEXT: usize = 20_000;

/// The requests of one library, read from and written to their file on
/// every request: the file is the truth, and may be edited by hand.
pub struct Store {
    file: PathBuf,
    library: PathBuf,
    /// The library's name as a load names it, `@pf-library`.
    name: String,
    sessions: Sessions,
    lock: Mutex<()>,
}

impl Store {
    /// The store of the library in `library`, an absolute path, named `name`.
    pub fn new(library: &Path, name: &str, sessions: Sessions) -> Self {
        Self {
            file: library.join("requests.json"),
            library: library.to_owned(),
            name: name.to_owned(),
            sessions,
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> Result<File, Refused> {
        match fs::read_to_string(&self.file) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(File {
                version: 1,
                requests: vec![],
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

    /// Every request, and the sessions the explorer may offer to start.
    pub fn list(&self) -> Result<serde_json::Value, Refused> {
        let file = self.read()?;
        Ok(serde_json::json!({
            "requests": file.requests,
            "sessions": {"t3": self.sessions.t3, "agent": self.sessions.agent},
        }))
    }

    /// Keep a new request and start its session. A copied command reads its
    /// prompt back from `origin`, the address the explorer reached.
    pub fn add(&self, new: New, origin: &str) -> Result<serde_json::Value, Refused> {
        let text = new.text.trim().to_owned();
        if text.is_empty() && new.repair.is_none() {
            return Err(Refused::new(
                400,
                "a part to add is a link, a part number or notes",
            ));
        }
        if text.len() > MAX_TEXT {
            return Err(Refused::new(
                400,
                format!("a request is at most {MAX_TEXT} bytes"),
            ));
        }
        if let Via::T3 = new.via {
            if self.sessions.t3.is_none() {
                return Err(Refused::new(
                    409,
                    "T3 Code sessions are not enabled: start pf library serve with --t3 here or --t3 worktree",
                ));
            }
        }
        let _held = self
            .lock
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut file = self.read()?;
        let mut request = Request {
            id: file.requests.iter().map(|r| r.id).max().unwrap_or(0) + 1,
            text,
            repair: new.repair,
            created: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            session: None,
        };
        let (session, mut reply) = match new.via {
            Via::T3 => {
                let place = self.sessions.t3.expect("checked above");
                let (thread, link) = sessions::start_t3(
                    place,
                    &self.library,
                    &self.title(&request),
                    &self.prompt_of(&request),
                )?;
                let reply = serde_json::json!({"thread": thread, "link": link});
                (Session::T3 { thread, link }, reply)
            }
            Via::Command => {
                let url = format!("{origin}/requests/prompt?id={}", request.id);
                let command = sessions::command(&self.library, &self.sessions.agent, &url);
                (Session::Command, serde_json::json!({"command": command}))
            }
        };
        request.session = Some(session);
        reply["request"] = serde_json::to_value(&request)?;
        file.requests.push(request);
        self.write(&file)?;
        Ok(reply)
    }

    pub fn remove(&self, id: u32) -> Result<(), Refused> {
        let _held = self
            .lock
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut file = self.read()?;
        let before = file.requests.len();
        file.requests.retain(|r| r.id != id);
        if file.requests.len() == before {
            return Err(Refused::new(404, format!("there is no request {id}")));
        }
        self.write(&file)
    }

    /// The prompt request `id` was started with.
    pub fn prompt(&self, id: u32) -> Result<String, Refused> {
        let file = self.read()?;
        let request = (file.requests.iter())
            .find(|r| r.id == id)
            .ok_or_else(|| Refused::new(404, format!("there is no request {id}")))?;
        Ok(self.prompt_of(request))
    }

    fn title(&self, request: &Request) -> String {
        match &request.repair {
            Some(part) => format!("Repair {} in {}", part.name, self.name),
            None => {
                let first = request.text.lines().next().unwrap_or_default();
                let short: String = first.chars().take(60).collect();
                format!(
                    "Add to {}: {short}{}",
                    self.name,
                    if short.len() < first.len() { "…" } else { "" }
                )
            }
        }
    }

    /// What the session is asked: the skill to use, what the reader gave,
    /// and how the work is checked.
    fn prompt_of(&self, request: &Request) -> String {
        let library = self.library.display();
        let mut out = match &request.repair {
            Some(part) => format!(
                "Repair `{}` in the Pathfinder library {}, defined in `{}/{}`, in `{library}`. Use the adding-parts skill.\n",
                part.name, self.name, self.name, part.file
            ),
            None => format!(
                "Add a part to the Pathfinder library {}, in `{library}`. Use the adding-parts skill.\n",
                self.name
            ),
        };
        if !request.text.is_empty() {
            out += "\nWhat the reader gave, from the library explorer:\n";
            for line in request.text.lines() {
                let _ = writeln!(out, "> {line}");
            }
        }
        out += match &request.repair {
            Some(_) => "\nRead its values again from the manufacturer's source; what the source does not state goes in its `Datasheet(..., unread = ...)`, never a guess.",
            None => "\nSearch the library first (`pf library find`); if the part is there, say so and stop. Read every value from the manufacturer's source; what the source does not state goes in `Datasheet(..., unread = ...)`, never a guess.",
        };
        let _ = writeln!(
            out,
            " Finish with `pf library check {library}`: the explorer shows the part as it is saved."
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pf-requests-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn store(dir: &Path) -> Store {
        Store::new(
            dir,
            "@parts",
            Sessions {
                t3: None,
                agent: "claude".into(),
            },
        )
    }

    #[test]
    fn a_part_to_add_is_kept_with_its_command_and_its_prompt_names_the_skill() {
        let dir = temp("add");
        let store = store(&dir);
        let reply = store
            .add(
                New {
                    text: "https://example.com/r-24\nthe 24 V coil one".into(),
                    repair: None,
                    via: Via::Command,
                },
                "http://127.0.0.1:8100",
            )
            .unwrap();
        let quoted = sessions::shell_quote(&dir.to_string_lossy());
        assert_eq!(
            reply["command"],
            format!("cd {quoted} && claude \"$(curl -fsS 'http://127.0.0.1:8100/requests/prompt?id=1')\"")
        );
        let prompt = store.prompt(1).unwrap();
        assert!(
            prompt.starts_with("Add a part to the Pathfinder library @parts"),
            "{prompt}"
        );
        assert!(prompt.contains("Use the adding-parts skill."), "{prompt}");
        assert!(
            prompt.contains("> https://example.com/r-24\n> the 24 V coil one\n"),
            "{prompt}"
        );
        assert!(prompt.contains("pf library check"), "{prompt}");
        assert_eq!(
            store.list().unwrap()["requests"][0]["session"],
            serde_json::json!({"via": "command"})
        );
        assert_eq!(
            store.title(&store.read().unwrap().requests[0]),
            "Add to @parts: https://example.com/r-24"
        );

        store.remove(1).unwrap();
        assert_eq!(store.list().unwrap()["requests"], serde_json::json!([]));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_repair_names_its_part_and_an_empty_add_or_a_thread_without_t3_is_refused() {
        let dir = temp("repair");
        let store = store(&dir);
        store
            .add(
                New {
                    text: String::new(),
                    repair: Some(Part {
                        file: "relays.star".into(),
                        name: "Relay".into(),
                    }),
                    via: Via::Command,
                },
                "http://127.0.0.1:8100",
            )
            .unwrap();
        let prompt = store.prompt(1).unwrap();
        assert!(
            prompt.starts_with(
                "Repair `Relay` in the Pathfinder library @parts, defined in `@parts/relays.star`"
            ),
            "{prompt}"
        );
        let empty = New {
            text: " ".into(),
            repair: None,
            via: Via::Command,
        };
        assert_eq!(store.add(empty, "").unwrap_err().status, 400);
        let thread = New {
            text: "R-24".into(),
            repair: None,
            via: Via::T3,
        };
        assert_eq!(store.add(thread, "").unwrap_err().status, 409);
        fs::remove_dir_all(dir).unwrap();
    }
}
