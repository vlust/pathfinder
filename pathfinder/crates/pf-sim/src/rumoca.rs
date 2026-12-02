//! Rumoca, driven as a child process: `rumoca sim Plant.mo --serve-stdio`
//! speaks one JSON command per line on stdin and answers one JSON event per
//! line on stdout, after an unsolicited `hello`.
//!
//! [`find`] locates the binary: `PF_RUMOCA`, else `rumoca` on the `PATH`.
//! [`Session`] is one running simulation; it is closed, and its child
//! reaped, when it is dropped, and killed by the kernel when the thread
//! that started it ends. Whatever Rumoca writes on stderr is kept and
//! returned with the error it explains.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::tables::PlantFile;

/// The Rumoca release this crate is written against.
pub const VERSION: &str = "0.10.4";

/// How to install it.
pub const INSTALL: &str =
    "cargo install --git https://github.com/CogniPilot/rumoca --tag v0.10.4 --locked rumoca";

/// Why a session failed.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Rumoca is not installed: set PF_RUMOCA to its binary, or put rumoca on the PATH; install v{VERSION} with `{INSTALL}`")]
    NotFound,
    #[error("could not run {0}: {1}")]
    Spawn(PathBuf, std::io::Error),
    /// Rumoca ended or answered nothing; `stderr` is what it said.
    #[error("rumoca ended: {message}\n{stderr}")]
    Ended { message: String, stderr: String },
    /// Rumoca answered a command with an error event.
    #[error("rumoca refused {command}: {code} {message}\n{stderr}")]
    Refused {
        command: String,
        code: String,
        message: String,
        stderr: String,
    },
    #[error("rumoca answered {0}, which is not an event")]
    Protocol(String),
}

/// A Rumoca binary that was found, and its version.
#[derive(Debug, Clone, PartialEq)]
pub struct Rumoca {
    pub path: PathBuf,
    pub version: String,
}

impl Rumoca {
    /// Whether it is the release this crate is written against.
    pub fn pinned(&self) -> bool {
        self.version == VERSION
    }
}

/// Find Rumoca: `PF_RUMOCA`, else `rumoca` on the `PATH`, with its version.
pub fn find() -> Result<Rumoca, SessionError> {
    let path = match std::env::var_os("PF_RUMOCA") {
        Some(path) => PathBuf::from(path),
        None => std::env::var_os("PATH")
            .into_iter()
            .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
            .map(|dir| dir.join("rumoca"))
            .find(|candidate| candidate.is_file())
            .ok_or(SessionError::NotFound)?,
    };
    let out = Command::new(&path)
        .arg("--version")
        .output()
        .map_err(|e| SessionError::Spawn(path.clone(), e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text
        .split_whitespace()
        .last()
        .unwrap_or_default()
        .to_owned();
    Ok(Rumoca { path, version })
}

/// One running simulation.
pub struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    stderr: Arc<Mutex<String>>,
    /// The `hello` event Rumoca opened with.
    pub hello: Value,
    /// The session time after the last command, in seconds.
    pub time: f64,
}

impl Session {
    /// Start a compiled plant in `dir` as `plant.json` says, each input at
    /// its initial value. Returns once Rumoca has compiled and initialised
    /// the model and said hello.
    pub fn start(rumoca: &Rumoca, dir: &Path, plant: &PlantFile) -> Result<Session, SessionError> {
        let mut args: Vec<String> = vec!["sim".into(), plant.files[0].clone()];
        for file in &plant.files[1..] {
            args.push("--source-root".into());
            args.push(file.clone());
        }
        args.extend([
            "-m".into(),
            plant.model.clone(),
            "--serve-stdio".into(),
            "--solver".into(),
            plant.solver.name.clone(),
            "--t-end".into(),
            plant.solver.t_end.to_string(),
        ]);
        for input in &plant.inputs {
            args.push("--input".into());
            args.push(format!("{}={}", input.input, input.initial));
        }
        Session::spawn(&rumoca.path, dir, &args)
    }

    /// Start `rumoca` with `args` in `dir` and read its hello.
    pub fn spawn(binary: &Path, dir: &Path, args: &[String]) -> Result<Session, SessionError> {
        let mut command = Command::new(binary);
        // Rumoca ends with the process that started it, however that one
        // ends: a plant killed outright leaves no solver behind.
        pf_ops::supervise::die_with_parent(&mut command, 9);
        let mut child = command
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| SessionError::Spawn(binary.to_owned(), e))?;
        let stderr = Arc::new(Mutex::new(String::new()));
        let mut pipe = child.stderr.take().expect("stderr is piped");
        let kept = stderr.clone();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                if let Ok(mut text) = kept.lock() {
                    text.push_str(&String::from_utf8_lossy(&buffer[..n]));
                }
            }
        });
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        let mut session = Session {
            child,
            stdin,
            stdout,
            stderr,
            hello: Value::Null,
            time: 0.0,
        };
        session.hello = session.read("hello")?;
        Ok(session)
    }

    fn stderr(&mut self) -> String {
        // The reader thread may still be draining what a dying child wrote.
        let _ = self.child.try_wait();
        std::thread::sleep(std::time::Duration::from_millis(20));
        self.stderr.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn read(&mut self, command: &str) -> Result<Value, SessionError> {
        let mut line = String::new();
        let n = self.stdout.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            return Err(SessionError::Ended {
                message: format!("no answer to {command}"),
                stderr: self.stderr(),
            });
        }
        let event: Value =
            serde_json::from_str(&line).map_err(|_| SessionError::Protocol(line.clone()))?;
        if event["event"] == "error" {
            return Err(SessionError::Refused {
                command: command.into(),
                code: event["code"].as_str().unwrap_or_default().into(),
                message: event["message"].as_str().unwrap_or_default().into(),
                stderr: self.stderr(),
            });
        }
        if let Some(time) = event["time"].as_f64() {
            self.time = time;
        }
        Ok(event)
    }

    /// Send one command and read its event.
    pub fn send(&mut self, command: Value) -> Result<Value, SessionError> {
        let name = command["command"].as_str().unwrap_or_default().to_owned();
        let mut line = command.to_string();
        line.push('\n');
        let written = self.stdin.as_mut().map(|stdin| {
            stdin
                .write_all(line.as_bytes())
                .and_then(|()| stdin.flush())
        });
        if !matches!(written, Some(Ok(()))) {
            return Err(SessionError::Ended {
                message: format!("could not send {name}"),
                stderr: self.stderr(),
            });
        }
        self.read(&name)
    }

    /// Set several inputs at once; they take effect on the next step.
    pub fn set_inputs(&mut self, inputs: &[(String, f64)]) -> Result<(), SessionError> {
        self.send(json!({"command": "set_inputs", "inputs": inputs}))
            .map(|_| ())
    }

    /// Advance by `dt` seconds; returns the session time.
    pub fn step(&mut self, dt: f64) -> Result<f64, SessionError> {
        self.send(json!({"command": "step", "dt": dt}))?;
        Ok(self.time)
    }

    /// Read variables by name, in the order given; `None` for a name that
    /// is not a variable.
    pub fn values(&mut self, names: &[String]) -> Result<Vec<Option<f64>>, SessionError> {
        let event = self.send(json!({"command": "values", "names": names}))?;
        Ok(event["values"]
            .as_array()
            .map(|values| values.iter().map(Value::as_f64).collect())
            .unwrap_or_default())
    }

    /// Every solver variable's name.
    pub fn variable_names(&mut self) -> Result<Vec<String>, SessionError> {
        let event = self.send(json!({"command": "variable_names"}))?;
        Ok(serde_json::from_value(event["names"].clone()).unwrap_or_default())
    }

    /// The declared inputs' names.
    pub fn input_names(&mut self) -> Result<Vec<String>, SessionError> {
        let event = self.send(json!({"command": "input_names"}))?;
        Ok(serde_json::from_value(event["names"].clone()).unwrap_or_default())
    }

    /// Initialise again at `time`.
    pub fn reset(&mut self, time: f64) -> Result<(), SessionError> {
        self.send(json!({"command": "reset", "time": time}))
            .map(|_| ())
    }

    /// End the session and wait for the child.
    pub fn close(mut self) -> Result<(), SessionError> {
        self.send(json!({"command": "close"}))?;
        self.stdin.take();
        let _ = self.child.wait();
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Closing stdin ends a session that was not closed; a child that
        // does not end on that is killed. Either way it is reaped.
        self.stdin.take();
        for _ in 0..50 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
