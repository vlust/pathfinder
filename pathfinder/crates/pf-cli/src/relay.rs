//! The agent relay: an agent outside the browser using the viewer a person
//! has open.
//!
//! The viewer's agent bridge (UI SDK's `snapshot`, `act` and `query`) runs in
//! the page, because that is where the components are. An agent runs in a
//! terminal or a T3 Code thread. `pf watch` stands between them: `pf mcp`
//! hands it a tool call, the page collects the call on its next poll, runs
//! it, and posts the result back, which `pf mcp` returns to the agent. The
//! person's own changes travel the other way, so the agent can ask what they
//! looked at since it last did.
//!
//! The page is the authority on what an agent may do there: it describes its
//! tools (`POST /agent/tools`), and its `allow` policy asks the person before
//! anything that writes. The relay only carries calls; it holds no design.
//!
//! - `GET /agent/next`: the page's poll. Held until a call waits, up to
//!   [`HOLD`]; then `{id, tool, input}`, or nothing (204).
//! - `POST /agent/result/<id>`: what the call returned.
//! - `POST /agent/tools` / `GET /agent/tools`: the page's tool descriptions,
//!   and whether a page is polling now.
//! - `POST /agent/changes` / `GET /agent/changes?after=<seq>`: the person's
//!   changes, numbered, so a reader asks for those after the last it saw.
//! - `POST /agent/call`: `{tool, input}` from `pf mcp`, answered with the
//!   page's result once it comes, or refused when no page is polling.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::comments::Refused;

/// How long a page's poll is held open when no call is waiting.
pub const HOLD: Duration = Duration::from_secs(25);
/// How long a call waits for the page to answer: a step that asks the person
/// first waits for them.
const ANSWER: Duration = Duration::from_secs(120);
/// A page that has not polled for this long is taken to be closed.
const GONE: Duration = Duration::from_secs(35);
/// The person's changes kept for an agent that has not asked yet.
const KEPT: usize = 500;

#[derive(Default)]
pub struct Relay {
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Default)]
struct State {
    tools: Option<Value>,
    waiting: VecDeque<(u64, Value)>,
    answered: HashMap<u64, Value>,
    next: u64,
    polled: Option<Instant>,
    changes: VecDeque<(u64, Value)>,
    seq: u64,
}

impl State {
    fn open(&self) -> bool {
        self.polled.is_some_and(|at| at.elapsed() < GONE)
    }
}

#[derive(Deserialize)]
pub struct Call {
    pub tool: String,
    #[serde(default)]
    pub input: Value,
}

impl Relay {
    /// The page's poll: the next call, once one waits, or none after `hold`.
    pub fn next(&self, hold: Duration) -> Option<Value> {
        let mut state = self.state.lock().unwrap();
        state.polled = Some(Instant::now());
        let (mut state, _) = self
            .wake
            .wait_timeout_while(state, hold, |state| state.waiting.is_empty())
            .unwrap();
        // A page that is polling is open, however long the poll was held.
        state.polled = Some(Instant::now());
        let (id, call) = state.waiting.pop_front()?;
        Some(json!({"id": id.to_string(), "tool": call["tool"], "input": call["input"]}))
    }

    /// What the page answered to call `id`.
    pub fn answer(&self, id: &str, output: Value) -> Result<(), Refused> {
        let id: u64 = id
            .parse()
            .map_err(|_| Refused::new(404, format!("there is no call {id}")))?;
        let mut state = self.state.lock().unwrap();
        state.answered.insert(id, output);
        self.wake.notify_all();
        Ok(())
    }

    /// Hand a call to the page and wait for its answer.
    pub fn call(&self, call: Call) -> Result<Value, Refused> {
        self.call_within(call, ANSWER)
    }

    fn call_within(&self, call: Call, within: Duration) -> Result<Value, Refused> {
        if !matches!(call.tool.as_str(), "snapshot" | "act" | "query") {
            return Err(Refused::new(
                404,
                format!("the viewer has no tool {:?}", call.tool),
            ));
        }
        let mut state = self.state.lock().unwrap();
        if !state.open() {
            return Err(Refused::new(
                503,
                "no viewer is open: open the page pf watch serves in a browser",
            ));
        }
        state.next += 1;
        let id = state.next;
        state
            .waiting
            .push_back((id, json!({"tool": call.tool, "input": call.input})));
        self.wake.notify_all();
        let (mut state, _) = self
            .wake
            .wait_timeout_while(state, within, |state| !state.answered.contains_key(&id))
            .unwrap();
        if let Some(output) = state.answered.remove(&id) {
            return Ok(output);
        }
        // Not collected, or collected and never answered: either way the
        // call is over, and a late answer is dropped.
        state.waiting.retain(|(waiting, _)| *waiting != id);
        Err(Refused::new(504, "the viewer did not answer in time"))
    }

    pub fn set_tools(&self, tools: Value) {
        self.state.lock().unwrap().tools = Some(tools);
    }

    /// The page's tools, and whether a page is open to run them.
    pub fn tools(&self) -> Value {
        let state = self.state.lock().unwrap();
        json!({"tools": state.tools.clone().unwrap_or(json!([])), "viewer": state.open()})
    }

    /// Keep what the person changed, numbered in the order it came.
    pub fn record(&self, changes: Vec<Value>) {
        let mut state = self.state.lock().unwrap();
        for change in changes {
            state.seq += 1;
            let seq = state.seq;
            state.changes.push_back((seq, change));
        }
        while state.changes.len() > KEPT {
            state.changes.pop_front();
        }
    }

    /// The person's changes after `after`, and the number to ask after next.
    pub fn changes(&self, after: u64) -> Value {
        let state = self.state.lock().unwrap();
        let changes: Vec<&Value> = (state.changes.iter())
            .filter(|(seq, _)| *seq > after)
            .map(|(_, change)| change)
            .collect();
        json!({"changes": changes, "next": state.seq, "viewer": state.open()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, thread};

    #[test]
    fn a_call_goes_to_the_polling_page_and_its_answer_comes_back() {
        let relay = Arc::new(Relay::default());
        // The page polls once before the call, as an open page does.
        assert!(relay.next(Duration::ZERO).is_none());
        let page = {
            let relay = relay.clone();
            thread::spawn(move || {
                let call = relay.next(Duration::from_secs(5)).expect("a call");
                assert_eq!(call["tool"], "act");
                assert_eq!(call["input"]["steps"][0]["ref"], "plant/VEHICLE/TK-101");
                let id = call["id"].as_str().unwrap().to_owned();
                relay.answer(&id, json!({"ok": true})).unwrap();
            })
        };
        let input = json!({"steps": [{"ref": "plant/VEHICLE/TK-101", "action": "select"}]});
        let output = relay
            .call(Call {
                tool: "act".into(),
                input,
            })
            .unwrap();
        assert_eq!(output, json!({"ok": true}));
        page.join().unwrap();
    }

    #[test]
    fn a_call_without_an_open_page_is_refused_at_once() {
        let relay = Relay::default();
        let refused = relay
            .call(Call {
                tool: "snapshot".into(),
                input: json!({}),
            })
            .unwrap_err();
        assert_eq!(refused.status, 503);
    }

    #[test]
    fn an_unanswered_call_times_out_and_leaves_no_call_behind() {
        let relay = Relay::default();
        relay.next(Duration::ZERO);
        let call = Call {
            tool: "snapshot".into(),
            input: json!({}),
        };
        let refused = relay
            .call_within(call, Duration::from_millis(20))
            .unwrap_err();
        assert_eq!(refused.status, 504);
        assert!(
            relay.next(Duration::ZERO).is_none(),
            "the page is not handed a call nobody waits for"
        );
    }

    #[test]
    fn only_the_page_tools_are_relayed() {
        let relay = Relay::default();
        relay.next(Duration::ZERO);
        let refused = relay
            .call(Call {
                tool: "eval".into(),
                input: json!({}),
            })
            .unwrap_err();
        assert_eq!(refused.status, 404);
    }

    #[test]
    fn changes_are_read_after_the_last_one_seen() {
        let relay = Relay::default();
        relay.record(vec![json!({"label": "Selection", "value": "plant/A"})]);
        relay.record(vec![json!({"label": "View", "value": "bom"})]);
        let first = relay.changes(0);
        assert_eq!(first["changes"].as_array().unwrap().len(), 2);
        assert_eq!(first["next"], 2);
        relay.record(vec![json!({"label": "Scope", "value": "plant/STATION"})]);
        let later = relay.changes(2);
        assert_eq!(
            later["changes"],
            json!([{"label": "Scope", "value": "plant/STATION"}])
        );
    }
}
