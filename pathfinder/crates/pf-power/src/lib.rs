//! Steady-state DC loading, opt-in through the project root's pf.power-study.
//! Libraries supply electrical facts. The only other inputs are the design
//! and contiguous runs of mounted parts, with gaps already removed as cuts.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{AspectError, Finding, Outcome};
use pf_ir::{Design, Index, Instance};
use serde::Deserialize;

mod rail;
mod trace;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    ambient: Option<f64>,
    reserve: BTreeMap<String, f64>,
}

struct Cartridge {
    part: String,
    limit: f64,
}

// Read the exact same purchased item as the bill. Other fitted accessories
// on a holder have no effect on the protective device rating.
fn cartridge(holder: &Instance) -> Result<Option<Cartridge>, AspectError> {
    let bad = || AspectError::new(&holder.path, "expected one compatible rated fuse cartridge");
    let mut link = None;
    for item in holder
        .aspects
        .get("pf.parts")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        if item["role"] != "cartridge" {
            continue;
        }
        let part = &item["part"];
        let size = holder.aspects.get("part").and_then(|p| p["fuse"].as_str());
        if link.is_some()
            || part["kind"] != "fuse"
            || size.is_none()
            || part["size"].as_str() != size
        {
            return Err(bad());
        }
        let current =
            pf_aspects::Quantity::deserialize(&part["rated_current"]).map_err(|_| bad())?;
        let limit = current.value
            * match current.unit.as_str() {
                "µA" => 0.001,
                "mA" => 1.0,
                "A" => 1000.0,
                "kA" => 1e6,
                _ => return Err(bad()),
            };
        if !limit.is_finite() || limit <= 0.0 {
            return Err(bad());
        }
        link = Some(Cartridge {
            part: part["mpn"].as_str().ok_or_else(bad)?.to_owned(),
            limit,
        });
    }
    Ok(link)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Fact {
    Source {
        pin: String,
        ret: String,
        limit: f64,
    },
    Consumer {
        pin: String,
        ret: String,
        ma: Option<f64>,
        typical: bool,
        optional: bool,
    },
    Fuse {
        feed: String,
        out: String,
    },
    FuseLimit {
        pin: String,
        maximum: f64,
    },
    Contact {
        feed: String,
        out: String,
        limit: f64,
    },
    Outputs {
        feed: String,
        ret: String,
        pins: Vec<String>,
        each: f64,
        total: Option<f64>,
        at: Option<f64>,
    },
    Return {
        pin: String,
        ret: String,
    },
    RailSupply {
        bus: String,
        pin: String,
        ret: String,
        idle: f64,
        ratio: f64,
        limits: Vec<[f64; 3]>,
        max_passive: Option<usize>,
    },
    RailLoad {
        passive: bool,
        bus: String,
        ma: Option<f64>,
        typical: bool,
    },
    RailEnd {
        bus: String,
    },
}

fn read<'a, T: Deserialize<'a>>(part: &'a Instance, key: &str) -> Result<Option<T>, AspectError> {
    part.aspects
        .get(key)
        .map(|v| {
            T::deserialize(v).map_err(|e| AspectError::new(format!("{}: {key}", part.path), e))
        })
        .transpose()
}

type Facts<'a> = BTreeMap<&'a str, Vec<Fact>>;

/// All currents are mA. Estimates can exceed a planning budget but cannot
/// establish a passing worst-case result.
#[derive(Default, Clone)]
struct Demand {
    upstream: Vec<String>,
    stated: f64,
    estimated: f64,
    issues: BTreeSet<String>,
    subjects: BTreeSet<String>,
}

impl Demand {
    fn add(&mut self, id: &str, ma: Option<f64>, typical: bool) {
        self.subjects.insert(id.into());
        match ma {
            Some(value) if typical => self.estimated += value,
            Some(value) => self.stated += value,
            None => {
                self.issues.insert(format!("unknown draw at {id}"));
            }
        }
    }

    fn merge(&mut self, other: &Self) {
        self.stated += other.stated;
        self.estimated += other.estimated;
        self.issues.extend(other.issues.iter().cloned());
        self.subjects.extend(other.subjects.iter().cloned());
    }
}

struct Report<'a> {
    index: Index<'a>,
    study: Study,
    findings: Vec<Finding>,
}

fn ma(value: f64) -> String {
    let n = format!("{value:.3}");
    format!("{} mA", n.trim_end_matches('0').trim_end_matches('.'))
}

impl Report<'_> {
    fn budget(
        &mut self,
        kind: &str,
        id: &str,
        limit: Option<f64>,
        mut demand: Demand,
        detail: &str,
    ) {
        let reserve = self.study.reserve.get(kind).copied().unwrap_or_default();
        let total = demand.stated + demand.estimated;
        let load = match (total, demand.issues.is_empty()) {
            (0.0, false) => "unknown".to_owned(),
            (_, false) => format!("{} subtotal", ma(total)),
            _ => ma(total),
        };
        let mut message = format!("{id} {kind} load {load}");
        if demand.estimated > 0.0 {
            message.push_str(&format!(" (includes {} estimated)", ma(demand.estimated)));
        }
        let exceeded = if let Some(rating) = limit {
            let available = rating * (1.0 - reserve / 100.0);
            message.push_str(&format!(" / {}", ma(available)));
            if reserve > 0.0 {
                message.push_str(&format!(" ({reserve}% reserve on {})", ma(rating)));
            }
            if total > available + 1e-9 && demand.stated <= available + 1e-9 {
                message.push_str(", estimated demand exceeds planning budget");
            }
            total > available + 1e-9
        } else {
            false
        };
        if !detail.is_empty() {
            message.push_str(&format!(", {detail}"));
        }
        if !demand.upstream.is_empty() {
            message.push_str(&format!(", fed by {}", demand.upstream.join(" ← ")));
        }
        for issue in &demand.issues {
            message.push_str(&format!(", {issue}"));
        }
        let outcome = if exceeded {
            Outcome::Fail
        } else if limit.is_none() || !demand.issues.is_empty() || demand.estimated > 0.0 {
            Outcome::Insufficient
        } else {
            Outcome::Pass
        };
        demand.subjects.insert(id.into());
        self.findings.push(Finding::new(
            &self.index,
            &format!("power-{kind}"),
            id,
            outcome,
            demand.subjects.into_iter().collect(),
            message,
        ));
    }
}

/// Check the declared budgets without consulting vendor names or layer-specific layout data.
pub fn check(design: &Design, rows: &[Vec<String>]) -> Result<Vec<Finding>, AspectError> {
    let mut study = None;
    for part in &design.instances {
        if let Some(policy) = read::<Study>(part, "pf.power-study")? {
            if part.path != design.root {
                return Err(AspectError::new(
                    &part.path,
                    "PowerStudy belongs on the project root",
                ));
            }
            if policy.reserve.iter().any(|(k, v)| {
                !matches!(
                    k.as_str(),
                    "source" | "fuse" | "contact" | "output" | "bank" | "bus"
                ) || !(0.0..100.0).contains(v)
            }) {
                return Err(AspectError::new(&part.path, "invalid power reserve"));
            }
            study = Some(policy);
        }
    }
    let Some(study) = study else {
        if let Some(part) = design
            .instances
            .iter()
            .find(|i| i.aspects.contains_key("pf.fuse-limits"))
        {
            return Err(AspectError::new(
                &part.path,
                "RequireFuse needs PowerStudy on the project root",
            ));
        }
        return Ok(vec![]);
    };
    let mut report = Report {
        index: design.index(),
        study,
        findings: vec![],
    };
    let mut facts = Facts::new();
    let mut links = BTreeMap::new();
    for part in &design.instances {
        if let Some(list) = read::<Vec<Fact>>(part, "pf.power")? {
            facts.insert(part.path.as_str(), list);
        }
        if let Some(link) = cartridge(part)? {
            links.insert(part.path.clone(), link);
        }
    }
    let buses = rail::loads(&facts, rows, &mut report);
    trace::check(design, &facts, links, buses, &mut report)?;
    if report.findings.is_empty() {
        report.findings.push(Finding::new(
            &report.index,
            "power-source",
            &design.root,
            Outcome::Insufficient,
            vec![design.root.clone()],
            "no declared DC supplies or loads",
        ));
    }
    Ok(report.findings)
}
