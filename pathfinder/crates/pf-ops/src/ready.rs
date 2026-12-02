//! Waiting for the participants a process needs before it starts.
//!
//! Phase order holds only between participants that have joined, so a plant
//! that starts stepping before its drivers are on the bus steps on values
//! nobody has carried yet. The plant waits for them by name first.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use pf_bus::Bus;

use crate::{Error, Result};

/// Waits until participants with each of `names` have joined `bus`. A name
/// listed twice needs two participants of that name. When `timeout` runs out
/// the error names those still missing; a superseded bus is an error at
/// once.
pub fn wait_for(bus: &Bus, names: &[&str], timeout: Duration) -> Result<()> {
    let start = Instant::now();
    loop {
        let mut have: HashMap<String, usize> = HashMap::new();
        for p in bus.participants() {
            *have.entry(p.name).or_default() += 1;
        }
        let mut missing = Vec::new();
        for name in names {
            match have.get_mut(*name) {
                Some(n) if *n > 0 => *n -= 1,
                _ => missing.push((*name).to_owned()),
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        if bus.superseded() {
            return Err(pf_bus::Error::Superseded {
                path: bus.path().to_owned(),
            }
            .into());
        }
        if start.elapsed() >= timeout {
            return Err(Error::NotJoined {
                missing,
                waited: timeout,
            });
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
