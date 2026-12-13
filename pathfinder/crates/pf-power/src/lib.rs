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
    unresolved: f64,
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
        self.unresolved += other.unresolved;
        self.estimated += other.estimated;
        self.issues.extend(other.issues.iter().cloned());
        self.subjects.extend(other.subjects.iter().cloned());
    }
}

struct Report<'a> {
    index: Index<'a>,
    study: Study,
    findings: Vec<Finding>,
    readings: Vec<PowerReading>,
}

fn ma(value: f64) -> String {
    let n = format!("{value:.3}");
    format!("{} mA", n.trim_end_matches('0').trim_end_matches('.'))
}

/// A physical quantity at a pin or rail, independent of policy. The
/// current is a subtotal when inputs are missing. None means no known draw.
#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
pub struct PowerReading {
    pub at: String,
    pub kind: String,
    pub current_ma: Option<f64>,
    pub estimated_ma: f64,
    // Stated demand whose feed or return could not be established.
    pub unresolved_ma: f64,
    pub rating_ma: Option<f64>,
    pub upstream: Vec<String>,
    pub subjects: Vec<String>,
    pub issues: Vec<String>,
    pub detail: String,
}

#[derive(Default)]
pub struct Analysis {
    pub readings: Vec<PowerReading>,
    pub findings: Vec<Finding>,
}

impl Report<'_> {
    fn record(
        &mut self,
        kind: &str,
        id: &str,
        rating_ma: Option<f64>,
        mut demand: Demand,
        detail: &str,
    ) {
        let total = demand.stated + demand.estimated;
        // Keep the measured pin first, before other points along its path.
        demand.subjects.remove(id);
        self.readings.push(PowerReading {
            at: id.into(),
            kind: kind.into(),
            rating_ma,
            current_ma: (total > 0.0 || demand.issues.is_empty()).then_some(total),
            estimated_ma: demand.estimated,
            unresolved_ma: demand.unresolved,
            upstream: demand.upstream,
            subjects: std::iter::once(id.to_owned())
                .chain(demand.subjects)
                .collect(),
            issues: demand.issues.into_iter().collect(),
            detail: detail.into(),
        });
    }
}

impl PowerReading {
    /// Compare a previously calculated load against a manufacturer rating
    /// and then a project margin. Only stated loads can prove a violation.
    fn verdict(&self, index: &Index, study: &Study) -> Option<Finding> {
        let kind = self.kind.as_str();
        if matches!(kind, "consumer" | "bus-load") {
            return None;
        }
        let id = &self.at;
        let reserve = study.reserve.get(kind).copied().unwrap_or_default();
        let load = match self.current_ma {
            None => "unknown".to_owned(),
            Some(value) if !self.issues.is_empty() => format!("{} subtotal", ma(value)),
            Some(value) => ma(value),
        };
        let mut message = format!("{id} {kind} load {load}");
        if self.estimated_ma > 0.0 {
            message.push_str(&format!(" (includes {} estimated)", ma(self.estimated_ma)));
        }
        let mut outcome = Outcome::Insufficient;
        if let Some(rating) = self.rating_ma {
            let available = rating * (1.0 - reserve / 100.0);
            message.push_str(&format!(" / {}", ma(available)));
            if reserve > 0.0 {
                message.push_str(&format!(" ({reserve}% reserve on {})", ma(rating)));
            }
            if let Some(total) = self.current_ma {
                if total - self.estimated_ma - self.unresolved_ma > rating + 1e-9 {
                    outcome = Outcome::Fail;
                } else if total - self.unresolved_ma > available + 1e-9 {
                    outcome = Outcome::Advisory;
                    message.push_str(if total - self.unresolved_ma > rating + 1e-9 {
                        ", estimated demand exceeds rating"
                    } else {
                        ", below requested reserve"
                    });
                } else if self.issues.is_empty() && self.estimated_ma == 0.0 {
                    outcome = Outcome::Pass;
                }
            }
        }
        if !self.detail.is_empty() {
            message.push_str(&format!(", {}", self.detail));
        }
        if !self.upstream.is_empty() {
            message.push_str(&format!(", fed by {}", self.upstream.join(" ← ")));
        }
        for issue in &self.issues {
            message.push_str(&format!(", {issue}"));
        }
        let mut finding = Finding::new(
            index,
            &format!("power-{kind}"),
            id,
            outcome,
            self.subjects.clone(),
            message,
        );
        if kind == "fuse" && self.rating_ma.is_none() {
            finding.cause = Some(format!("cartridge:{id}"));
        }
        Some(finding)
    }
}

pub fn check(design: &Design, rows: &[Vec<String>]) -> Result<Vec<Finding>, AspectError> {
    Ok(analyse(design, rows)?.findings)
}

/// Check the declared budgets without consulting vendor names or layer-specific layout data.
pub fn analyse(design: &Design, rows: &[Vec<String>]) -> Result<Analysis, AspectError> {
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
        return Ok(Analysis::default());
    };
    let mut report = Report {
        index: design.index(),
        study,
        findings: vec![],
        readings: vec![],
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
    report.findings.extend(
        report
            .readings
            .iter()
            .filter_map(|r| r.verdict(&report.index, &report.study)),
    );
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
    Ok(Analysis {
        readings: report.readings,
        findings: report.findings,
    })
}
