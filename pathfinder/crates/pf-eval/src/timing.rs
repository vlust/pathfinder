//! Where a command's time goes. A step marks itself with [`span`]; with
//! `PF_TIMES` set, `pf` prints every span after the command, each with how
//! long it took and how many times it ran, indented under the span it ran
//! in:
//!
//! ```text
//! PF_TIMES=1 pf check cabinet.star
//!     312 ms  pf
//!     251 ms    evaluate
//!       9 ms    views
//!       0 ms      model read  (0 times)
//!       0 ms      front view  (0 times)
//! ```
//!
//! A step that is kept between runs ([`crate::cache`]) marks the work it
//! did not have to do as well, so a report shows what a run read back and
//! what it worked out again, and a test can hold a command to reading back
//! what did not change.
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The variable that turns the report on.
pub const TIMES: &str = "PF_TIMES";

/// One step: its name, the steps it ran in, how long it took in all and
/// how many times it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub path: Vec<&'static str>,
    pub took: Duration,
    pub runs: usize,
}

struct Record {
    /// The spans open now, on any thread: a span opened on another thread
    /// stands under the main thread's innermost.
    open: Vec<&'static str>,
    steps: Vec<Step>,
}

static RECORD: Mutex<Record> = Mutex::new(Record {
    open: Vec::new(),
    steps: Vec::new(),
});

fn record() -> std::sync::MutexGuard<'static, Record> {
    RECORD.lock().unwrap_or_else(|e| e.into_inner())
}

/// A step under way; done when dropped.
pub struct Span {
    path: Vec<&'static str>,
    started: Instant,
    /// Whether it ran on the thread that opened its parent, and so stands
    /// in the stack of open spans.
    stacked: bool,
}

/// Mark a step from now until the span is dropped.
pub fn span(name: &'static str) -> Span {
    let mut record = record();
    let mut path = record.open.clone();
    path.push(name);
    let stacked = std::thread::current().name() == Some("main");
    if stacked {
        record.open.push(name);
    }
    Span {
        path,
        started: Instant::now(),
        stacked,
    }
}

/// Count a step that was not taken, as one that took no time: a model
/// whose view was read back rather than read, say.
pub fn skipped(name: &'static str) {
    let mut record = record();
    let mut path = record.open.clone();
    path.push(name);
    add(&mut record, path, Duration::ZERO, 0);
}

fn add(record: &mut Record, path: Vec<&'static str>, took: Duration, runs: usize) {
    match record.steps.iter_mut().find(|step| step.path == path) {
        Some(step) => {
            step.took += took;
            step.runs += runs;
        }
        None => record.steps.push(Step { path, took, runs }),
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        let took = self.started.elapsed();
        let mut record = record();
        if self.stacked {
            if let Some(at) = record
                .open
                .iter()
                .rposition(|name| Some(name) == self.path.last())
            {
                record.open.truncate(at);
            }
        }
        add(&mut record, std::mem::take(&mut self.path), took, 1);
    }
}

/// Every step marked so far, in the order each first started.
pub fn steps() -> Vec<Step> {
    let mut steps = record().steps.clone();
    // A step is listed under its parent, whatever order they ended in.
    let order: Vec<Vec<&'static str>> = steps.iter().map(|s| s.path.clone()).collect();
    let first = |path: &[&'static str]| order.iter().position(|p| p.starts_with(path));
    steps.sort_by_key(|step| {
        (1..=step.path.len())
            .map(|n| first(&step.path[..n]).unwrap_or(usize::MAX))
            .collect::<Vec<_>>()
    });
    steps
}

/// The report `PF_TIMES` asks for, or none where it is not set.
pub fn report() -> Option<String> {
    std::env::var_os(TIMES).filter(|v| !v.is_empty() && v != "0")?;
    let mut text = String::new();
    for step in steps() {
        let indent = "  ".repeat(step.path.len() - 1);
        let name = step.path.last().copied().unwrap_or_default();
        let runs = match step.runs {
            1 => String::new(),
            n => format!("  ({n} times)"),
        };
        text += &format!(
            "{:7.0} ms  {indent}{name}{runs}\n",
            step.took.as_secs_f64() * 1000.0
        );
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_counted_each_time_it_runs_and_a_skipped_one_takes_none() {
        {
            let _outer = span("outer test step");
            for _ in 0..2 {
                let _inner = span("inner test step");
            }
            skipped("skipped test step");
        }
        let runs = |name: &str| {
            let step = (steps().into_iter())
                .find(|s| s.path.last() == Some(&name))
                .unwrap_or_else(|| panic!("{name} is recorded"));
            (step.runs, step.took.is_zero())
        };
        assert_eq!(runs("outer test step").0, 1);
        assert_eq!(runs("inner test step").0, 2);
        assert_eq!(runs("skipped test step"), (0, true));
    }
}
