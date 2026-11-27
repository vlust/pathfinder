//! Running each loop of a system as a process of its own, and ending them
//! all: what a station's start-up does, and what `pf sim run` does around a
//! simulated plant.
//!
//! A [`Supervisor`] starts children and owns them. Each child is in a
//! process group of its own, so a Ctrl-C at the terminal reaches only the
//! supervisor, which ends the children in the order it chooses: the
//! sequence first so its `finally` still has a clock, the clock next, the
//! observers last. Each child is also told by the kernel to end with SIGTERM
//! when the supervisor dies (`PR_SET_PDEATHSIG`), however it dies, so a
//! killed supervisor leaves no process behind; a child that finds the
//! supervisor already gone when it starts refuses to start. A child's stdout
//! and stderr go to its log file, except a stdout the supervisor asked to
//! read. Dropping the supervisor kills and reaps whatever is still running,
//! each child's whole process group with it.
//!
//! The death signal is sent when the thread that started the child ends, not
//! the process: a supervisor starts its children from the thread that lives
//! as long as it does. Linux only, as the bus is.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const SIGKILL: i32 = 9;
/// Sent to end a child cleanly.
pub const SIGTERM: i32 = 15;
/// Sent to end a child as Ctrl-C would.
pub const SIGINT: i32 = 2;
const PR_SET_PDEATHSIG: i32 = 1;

extern "C" {
    fn prctl(option: i32, ...) -> i32;
    fn getppid() -> i32;
    fn setpgid(pid: i32, pgid: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}

/// Makes `command`'s process end with `signal` when the thread that starts
/// it ends, and refuse to start when its parent is already gone.
pub fn die_with_parent(command: &mut Command, signal: i32) {
    let parent = std::process::id() as i32;
    // SAFETY: the closure runs in the forked child before exec and calls
    // only `prctl` and `getppid`, both async-signal-safe, with plain
    // integers.
    unsafe {
        command.pre_exec(move || {
            if prctl(PR_SET_PDEATHSIG, signal as std::ffi::c_ulong) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if getppid() != parent {
                return Err(std::io::Error::other("the parent is gone"));
            }
            Ok(())
        });
    }
}

/// Sends `signal` to process `pid`; false when it no longer exists.
pub fn signal(pid: u32, signal: i32) -> bool {
    // SAFETY: `kill` takes plain integers.
    unsafe { kill(pid as i32, signal) == 0 }
}

/// One child as the supervisor knows it.
#[derive(Debug)]
struct Running {
    name: String,
    child: Child,
    log: PathBuf,
    status: Option<ExitStatus>,
}

/// A child that has ended.
#[derive(Debug, Clone)]
pub struct Exited {
    pub name: String,
    pub pid: u32,
    pub status: ExitStatus,
}

impl Exited {
    /// Its exit as a person reads it: `exit 0`, `exit 3`, `killed by signal 9`.
    pub fn describe(&self) -> String {
        describe(self.status)
    }
}

/// An exit status in words.
pub fn describe(status: ExitStatus) -> String {
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("exit {code}"),
        (None, Some(sig)) => format!("killed by signal {sig}"),
        _ => "ended".to_owned(),
    }
}

/// The children of one run.
#[derive(Debug, Default)]
pub struct Supervisor {
    children: Vec<Running>,
}

impl Supervisor {
    pub fn new() -> Supervisor {
        Supervisor::default()
    }

    /// Starts `command` as the child `name`, its stderr, and its stdout
    /// unless `read_stdout`, appended to `log`. With `read_stdout` the
    /// child's stdout is returned for the caller to read.
    pub fn spawn(
        &mut self,
        name: &str,
        mut command: Command,
        log: &Path,
        read_stdout: bool,
    ) -> std::io::Result<(u32, Option<ChildStdout>)> {
        if let Some(dir) = log.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = File::create(log)?;
        command
            .stdin(Stdio::null())
            .stderr(file.try_clone()?)
            .stdout(if read_stdout {
                Stdio::piped()
            } else {
                Stdio::from(file)
            });
        die_with_parent(&mut command, SIGTERM);
        // SAFETY: `setpgid` is async-signal-safe and takes plain integers.
        unsafe {
            command.pre_exec(|| {
                if setpgid(0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let pid = child.id();
        let stdout = child.stdout.take();
        self.children.push(Running {
            name: name.to_owned(),
            child,
            log: log.to_owned(),
            status: None,
        });
        Ok((pid, stdout))
    }

    /// Every child's name and pid, in the order they were started.
    pub fn pids(&self) -> Vec<(String, u32)> {
        self.children
            .iter()
            .map(|r| (r.name.clone(), r.child.id()))
            .collect()
    }

    fn find(&mut self, name: &str) -> Option<&mut Running> {
        self.children.iter_mut().find(|r| r.name == name)
    }

    /// The children that have ended since the last call, each reaped.
    pub fn poll(&mut self) -> Vec<Exited> {
        let mut ended = Vec::new();
        for r in &mut self.children {
            if r.status.is_some() {
                continue;
            }
            if let Ok(Some(status)) = r.child.try_wait() {
                r.status = Some(status);
                ended.push(Exited {
                    name: r.name.clone(),
                    pid: r.child.id(),
                    status,
                });
            }
        }
        ended
    }

    /// Whether the child `name` is still running, as of the last poll.
    pub fn running(&self, name: &str) -> bool {
        self.children
            .iter()
            .any(|r| r.name == name && r.status.is_none())
    }

    /// How the child `name` ended, if it has and was reaped.
    pub fn status(&self, name: &str) -> Option<ExitStatus> {
        self.children
            .iter()
            .find(|r| r.name == name)
            .and_then(|r| r.status)
    }

    /// Sends `sig` to the child `name` if it is still running.
    pub fn signal(&mut self, name: &str, sig: i32) {
        if let Some(r) = self.find(name) {
            if r.status.is_none() {
                signal(r.child.id(), sig);
            }
        }
    }

    /// Waits up to `timeout` for the child `name` to end; its status, or
    /// `None` if it is still running.
    pub fn wait(&mut self, name: &str, timeout: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            self.poll();
            let r = self.children.iter().find(|r| r.name == name)?;
            if r.status.is_some() {
                return r.status;
            }
            if start.elapsed() >= timeout {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Ends the children named in `order`, one after another: each is sent
    /// `sig` and given `grace` to end before it is killed with its process
    /// group. The rest are then ended the same way.
    pub fn stop(&mut self, order: &[&str], sig: i32, grace: Duration) {
        let mut names: Vec<String> = order.iter().map(|s| s.to_string()).collect();
        for r in &self.children {
            if !names.contains(&r.name) {
                names.push(r.name.clone());
            }
        }
        for name in names {
            self.poll();
            if !self.running(&name) {
                continue;
            }
            self.signal(&name, sig);
            if self.wait(&name, grace).is_none() {
                self.kill(&name);
            }
        }
    }

    /// Kills the child `name` and its process group, and reaps it.
    pub fn kill(&mut self, name: &str) {
        if let Some(r) = self.find(name) {
            let pid = r.child.id();
            signal(pid, SIGKILL);
            // SAFETY: a negative pid names the child's process group, which
            // it made its own at start; `kill` takes plain integers.
            unsafe { kill(-(pid as i32), SIGKILL) };
            if r.status.is_none() {
                r.status = r.child.wait().ok();
            }
        }
    }

    /// The last `lines` lines of the child `name`'s log.
    pub fn log_tail(&self, name: &str, lines: usize) -> String {
        let Some(r) = self.children.iter().find(|r| r.name == name) else {
            return String::new();
        };
        tail(&r.log, lines)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        let names: Vec<String> = self.children.iter().map(|r| r.name.clone()).collect();
        for name in names {
            self.poll();
            if self.running(&name) {
                self.kill(&name);
            } else if let Some(r) = self.find(&name) {
                // A child that ended leaves its group; anything it started
                // and left behind still goes.
                // SAFETY: as in `kill`.
                unsafe { kill(-(r.child.id() as i32), SIGKILL) };
            }
        }
    }
}

/// The last `lines` lines of the file at `path`; empty when it cannot be
/// read.
pub fn tail(path: &Path, lines: usize) -> String {
    let mut text = String::new();
    if File::open(path)
        .and_then(|mut f| f.read_to_string(&mut text))
        .is_err()
    {
        return String::new();
    }
    let mut kept: VecDeque<&str> = VecDeque::new();
    for line in text.lines() {
        if kept.len() == lines {
            kept.pop_front();
        }
        kept.push_back(line);
    }
    kept.into_iter().collect::<Vec<_>>().join("\n")
}

/// Reads the first line `stdout` writes, waiting up to `timeout`, and copies
/// everything after it to `log` on a thread of its own. `None` when the
/// stream ended or the time ran out first.
pub fn first_line(stdout: ChildStdout, log: &Path, timeout: Duration) -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let log = log.to_owned();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let n = reader.read_line(&mut line).unwrap_or(0);
        let _ = tx.send((n > 0).then(|| line.trim_end().to_owned()));
        let mut file = std::fs::OpenOptions::new().append(true).open(&log).ok();
        if let Some(f) = &mut file {
            let _ = writeln!(f, "{}", line.trim_end());
        }
        let mut buffer = [0u8; 4096];
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 {
                break;
            }
            if let Some(f) = &mut file {
                let _ = f.write_all(&buffer[..n]);
            }
        }
    });
    rx.recv_timeout(timeout).ok().flatten()
}
