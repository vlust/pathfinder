//! An experiment: a Starlark file beside a plant that says what one run of
//! it is. Which plant and how deep, from what state, at what step and pace,
//! what to record, and optionally a predefined sequence of commands, waits
//! and expectations and the steps that always follow it.
//!
//! A design never knows state and an experiment is nothing but state, so an
//! experiment has an evaluator of its own, built on the `starlark` crate
//! with the globals in [`values`] and nothing loaded. It reads in three
//! steps:
//!
//! 1. [`evaluate`] runs the file. `experiment(...)` records what the run is,
//!    and its `sequence` and `always` functions are then called once each:
//!    every `set`, `wait`, `until`, `expect`, `hold` and `mark` they call is
//!    a step, in the order called, with the line it was written on and the
//!    lines that called the function it is in. A sequence is a program that
//!    writes steps, so functions and loops write them too.
//! 2. [`Experiment::prepare`] builds the plant, compiles it once to learn
//!    what it simulates, checks every start value and parameter against the
//!    model's variables and their units, compiles it with them, and
//!    resolves every tag and variable of every step against the compiled
//!    bus. Every refusal names the experiment's file and line.
//! 3. [`Prepared::write`] writes the run directory: the compiled plant, the
//!    viewer, `sequence.json` (a [`pf_ops::Sequence`]) and `experiment.json`
//!    (an [`ExperimentRecord`] of the rest).
//!
//! Names: a signal is its tag, `"FV-101"`, its field implied: `set` when
//! commanded, `actual` when read. An instance, for `truth` and `world`, is
//! its tag, else its name when one instance has it, else its path; its
//! variables are attributes, `truth("TK-101").level`, and `start` and
//! `params` are keyed by them too. Values carry their units, `bar(3)` and `s(20)`, and
//! are converted to the unit of the slot or variable they meet; a number
//! with no unit where a unit is due, or a unit of another dimension, is
//! refused. A bare number is right for a value with no unit, a bool for an
//! on/off one.
//!
//! Control loops are no experiment's: an experiment names the plant's
//! control file, `control = "../control.star"` ([`control`]), whose loops
//! are resolved against the compiled bus with the steps and run beside the
//! plant. A sequence commands a loop through its slots, as values:
//! `set(loop("boom").setpoint, mm(300))`, `set(loop("boom").enable, True)`,
//! and reads them, `equal(loop("boom").state, "on")`, a state by its label.
//!
//! An example, `examples/methalox/sim/lox-fill.star`:
//!
//! ```python
//! """Fill the LOX tank, fluidics only."""
//!
//! def fill():
//!     set("VV-102", True)
//!     set("FV-301", True)
//!     set("FV-101", True)
//!     until(above(truth("TK-101").level, 0.6), timeout = s(90))
//!     expect(below("PT-101", bar(1)), "the open vent holds the tank near ambient")
//!
//! def make_safe():
//!     for valve in ["FV-101", "FV-301"]:
//!         set(valve, False)
//!
//! experiment(plant = "../plant.star", electrical = OFF, sequence = fill, always = make_safe)
//! ```

pub mod control;
pub mod values;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pf_build::Built;
use pf_bus::{Kind, Layout};
use pf_ops::{Condition, Control, OnFail, OnTimeout, Sequence, Step};
use serde::{Deserialize, Serialize};
use starlark::{
    environment::{Globals, GlobalsBuilder, LibraryExtension, Module},
    eval::Evaluator,
    syntax::{
        ast::{AstLiteral, Expr, Stmt},
        AstModule, Dialect,
    },
    values::{tuple::TupleRef, Value},
};

use crate::{compile, Compiled, Electrical, Options};
use values::{dimension, number, Part, Store};
pub use values::{Compare, Cond, Draft, Operand, Record, Setting, Target, Val, Written};

/// An experiment that cannot be read or does not fit its plant: where, and
/// why.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{at}: {message}")]
pub struct ExperimentError {
    /// `file:line`, or the file alone when no line is to blame.
    pub at: String,
    pub message: String,
}

impl ExperimentError {
    fn new(at: impl Into<String>, message: impl Into<String>) -> ExperimentError {
        ExperimentError {
            at: at.into(),
            message: message.into(),
        }
    }

    fn starlark(error: starlark::Error, file: &str) -> ExperimentError {
        let message = error.without_diagnostic().to_string();
        match error.span() {
            Some(span) => ExperimentError::new(values::line(span), message),
            None => ExperimentError::new(file, message),
        }
    }
}

/// An experiment as written, its names not yet looked up.
#[derive(Debug, Clone, PartialEq)]
pub struct Experiment {
    /// The file's stem: `lox-fill`.
    pub name: String,
    /// The file, as it was named.
    pub file: PathBuf,
    /// The file's leading string.
    pub doc: Option<String>,
    /// Where `experiment(...)` was called.
    pub at: String,
    /// The plant's root sheet, relative to the file as written.
    pub plant: String,
    pub config: BTreeMap<String, serde_json::Value>,
    pub electrical: Electrical,
    pub start: Vec<Setting>,
    pub params: Vec<Setting>,
    /// The step, in seconds.
    pub dt: f64,
    /// The real-time factor of an attended run.
    pub pace: f64,
    pub record: Record,
    /// Whether `sequence` was given: an experiment with an empty sequence
    /// still has one.
    pub has_sequence: bool,
    pub steps: Vec<Written>,
    pub always: Vec<Written>,
    /// The control file, relative to the experiment, as written.
    pub control: Option<String>,
}

/// The globals an experiment runs with: Starlark's standard ones, `struct`
/// to group a side of a plant by its tags, `print`, and [`values`].
pub fn globals() -> Globals {
    GlobalsBuilder::extended_by(&[LibraryExtension::StructType, LibraryExtension::Print])
        .with(values::definitions)
        .with(values::units)
        .build()
}

/// Reads and runs the experiment at `path`.
pub fn evaluate(path: &Path) -> Result<Experiment, ExperimentError> {
    let file = path.display().to_string();
    let source =
        std::fs::read_to_string(path).map_err(|e| ExperimentError::new(&file, e.to_string()))?;
    evaluate_source(path, &source)
}

fn docstring(ast: &AstModule) -> Option<String> {
    let Stmt::Statements(stmts) = &ast.statement().node else {
        return None;
    };
    match &stmts.first()?.node {
        Stmt::Expression(e) => match &e.node {
            Expr::Literal(AstLiteral::String(text)) => {
                let text = text.node.trim();
                (!text.is_empty()).then(|| text.to_owned())
            }
            _ => None,
        },
        _ => None,
    }
}

/// Runs `source` as the experiment at `path`: the path names it, places its
/// plant and labels its lines; it is not read.
pub fn evaluate_source(path: &Path, source: &str) -> Result<Experiment, ExperimentError> {
    let file = path.display().to_string();
    let ast = AstModule::parse(&file, source.to_owned(), &Dialect::Standard)
        .map_err(|e| ExperimentError::starlark(e, &file))?;
    let doc = docstring(&ast);
    let globals = globals();
    let store = Store::default();
    Module::with_temp_heap(|module| -> Result<(), ExperimentError> {
        let mut eval = Evaluator::new(&module);
        eval.extra = Some(&store);
        eval.eval_module(ast, &globals)
            .map_err(|e| ExperimentError::starlark(e, &file))?;
        let functions: Vec<Value> = match module.extra_value() {
            Some(v) => TupleRef::from_value(v)
                .map(|t| t.content().to_vec())
                .unwrap_or_default(),
            None => Vec::new(),
        };
        for (f, part) in functions.into_iter().zip([Part::Steps, Part::Always]) {
            if f.is_none() {
                continue;
            }
            store.state.borrow_mut().part = Some(part);
            let called = eval.eval_function(f, &[], &[]);
            store.state.borrow_mut().part = None;
            called.map_err(|e| ExperimentError::starlark(e, &file))?;
        }
        Ok(())
    })?;
    let state = store.state.into_inner();
    let settings = state.settings.ok_or_else(|| {
        ExperimentError::new(
            &file,
            "an experiment calls experiment(plant = ..., ...) to say what it runs",
        )
    })?;
    let has_sequence = settings.has_sequence;
    Ok(Experiment {
        name: path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "experiment".into()),
        file: path.to_owned(),
        doc,
        at: settings.at,
        plant: settings.plant,
        config: settings.config,
        electrical: settings.electrical,
        start: settings.start,
        params: settings.params,
        dt: settings.dt,
        pace: settings.pace,
        record: settings.record,
        has_sequence,
        steps: state.steps,
        always: state.always,
        control: settings.control,
    })
}

/// What a run overrides of its experiment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overrides {
    pub electrical: Option<Electrical>,
    pub pace: Option<f64>,
}

/// An experiment ready to run: the plant built and compiled with it, and
/// every step resolved to slots.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub record: ExperimentRecord,
    pub built: Built,
    pub compiled: Compiled,
    pub options: Options,
    pub sequence: Option<Sequence>,
    /// The loops `pf bus control` runs, when the experiment names a control
    /// file.
    pub control: Option<Control>,
}

/// `experiment.json`: what a run was, beside its tables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperimentRecord {
    pub name: String,
    /// The experiment file, as it was named.
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// The plant's root sheet, as the run read it.
    pub plant: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub config: BTreeMap<String, serde_json::Value>,
    pub electrical: Electrical,
    /// By instance path, then variable, in SI.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub start: BTreeMap<String, BTreeMap<String, f64>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, BTreeMap<String, f64>>,
    pub dt: f64,
    pub pace: f64,
    /// The slot prefixes recorded; every slot when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub record: Vec<String>,
    /// Where each step of `sequence.json` was written, by position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finally: Vec<String>,
    /// The control file, as the run read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<String>,
    /// Where each loop of `control.json` was written, by position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loops: Vec<String>,
}

/// The instances of a design by the names an experiment may use.
struct Names {
    by_tag: BTreeMap<String, Vec<String>>,
    by_name: BTreeMap<String, Vec<String>>,
    paths: BTreeSet<String>,
}

impl Names {
    /// The design's instances by tag and name, and by the tag the compiled
    /// view gives an instance whose signals carry its name.
    fn new(built: &Built, view: &crate::View) -> Names {
        let mut names = Names {
            by_tag: BTreeMap::new(),
            by_name: BTreeMap::new(),
            paths: BTreeSet::new(),
        };
        for i in &built.design.instances {
            names.paths.insert(i.path.clone());
            if let Some(tag) = i.attributes.get("tag").and_then(|v| v.as_str()) {
                names
                    .by_tag
                    .entry(tag.to_owned())
                    .or_default()
                    .push(i.path.clone());
            }
            let last = i.path.rsplit('/').next().unwrap_or(&i.path);
            names
                .by_name
                .entry(last.to_owned())
                .or_default()
                .push(i.path.clone());
        }
        for (path, instance) in &view.instances {
            if let Some(tag) = &instance.tag {
                let paths = names.by_tag.entry(tag.clone()).or_default();
                if !paths.contains(path) {
                    paths.push(path.clone());
                }
            }
        }
        names
    }

    /// The path of the instance `name` stands for.
    fn path(&self, name: &str) -> Result<String, String> {
        for (table, what) in [(&self.by_tag, "tag"), (&self.by_name, "name")] {
            match table.get(name).map(Vec::as_slice) {
                Some([one]) => return Ok(one.clone()),
                Some(many) if many.len() > 1 => {
                    return Err(format!(
                        "{name} is the {what} of {}; name one by its path",
                        many.join(" and ")
                    ))
                }
                _ => {}
            }
        }
        if self.paths.contains(name) {
            return Ok(name.to_owned());
        }
        Err(format!(
            "the plant has no instance {name}: not a tag, a name or a path of the design"
        ))
    }
}

/// The compiled bus and what an experiment's names resolve to on it.
struct Plant<'a> {
    layout: BTreeMap<&'a str, &'a pf_bus::Slot>,
    names: &'a Names,
    control: Option<&'a Control>,
}

/// What a slot is used for in a step.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Read,
    Command,
}

impl Plant<'_> {
    fn has(&self, slot: &str) -> bool {
        self.layout.contains_key(slot)
    }

    /// The variables an instance has under a section, `model` or `world`.
    fn variables(&self, section: &str, path: &str) -> Vec<String> {
        let prefix = format!("{section}/{path}.");
        self.layout
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix))
            .map(str::to_owned)
            .collect()
    }

    fn signals(&self) -> Vec<String> {
        let mut tags: Vec<String> = self
            .layout
            .keys()
            .filter_map(|k| k.strip_prefix("sig/"))
            .filter_map(|k| k.rsplit_once('.').map(|(t, _)| t.to_owned()))
            .collect();
        tags.dedup();
        tags
    }

    fn slot(&self, target: &Target, usage: Use) -> Result<String, String> {
        match target {
            Target::Signal(tag) => {
                let set = format!("sig/{tag}.set");
                let actual = format!("sig/{tag}.actual");
                match usage {
                    Use::Command if self.has(&set) => return Ok(set),
                    Use::Command if self.has(&actual) => {
                        return Err(format!("{tag} is a reading: it has no set to command"))
                    }
                    Use::Read if self.has(&actual) => return Ok(actual),
                    Use::Read if self.has(&set) => {
                        return Err(format!("{tag} is a command: it reads nothing back"))
                    }
                    _ => {}
                }
                if let Ok(path) = self.names.path(tag) {
                    let truth = self.variables("model", &path);
                    if !truth.is_empty() {
                        return Err(format!(
                            "{tag} has no signal: nothing on the plant reads it; what the model computes for it is truth({tag:?}).{}",
                            truth.join(", .")
                        ));
                    }
                }
                Err(format!(
                    "the plant has no signal {tag}; its signals are {}",
                    self.signals().join(", ")
                ))
            }
            Target::Truth(name, var) => {
                if usage == Use::Command {
                    return Err(format!(
                        "truth({name:?}).{var} is what the model computes and cannot be set: command a signal, or do it by hand with world(...)"
                    ));
                }
                let path = self.names.path(name)?;
                let slot = format!("model/{path}.{var}");
                if self.has(&slot) {
                    return Ok(slot);
                }
                match self.variables("model", &path).as_slice() {
                    [] => Err(format!("{name} ({path}) is not simulated")),
                    vars => Err(format!(
                        "{name} has no simulated variable {var}: it has {}",
                        vars.join(", ")
                    )),
                }
            }
            Target::Loop(name, field) => match self.control {
                None => Err(format!(
                    "there is no loop {name}: the experiment names no control file, experiment(..., control = \"../control.star\")"
                )),
                Some(c) => control::field_slot(c, name, field, usage == Use::Command),
            },
            Target::World(name, var) => {
                let path = self.names.path(name)?;
                let slot = format!("world/{path}.{var}");
                if self.has(&slot) {
                    return Ok(slot);
                }
                match self.variables("world", &path).as_slice() {
                    [] => Err(format!("nothing is done to {name} by hand in this plant")),
                    vars => Err(format!(
                        "{name} has nothing done by hand called {var}: it has {}",
                        vars.join(", ")
                    )),
                }
            }
        }
    }

    fn unit(&self, slot: &str) -> (&str, bool) {
        let s = self.layout[slot];
        (s.unit.as_str(), s.kind == Kind::Bool)
    }

    /// `value` for `slot`: in its unit, or one of its labels.
    fn value(&self, value: &Val, slot: &str, what: &str) -> Result<f64, String> {
        if let Kind::Enum { labels } = &self.layout[slot].kind {
            return match value {
                Val::Text(t) => labels
                    .iter()
                    .position(|l| l == t)
                    .map(|i| i as f64)
                    .ok_or_else(|| format!("{what} is one of {}; not {t:?}", labels.join(", "))),
                v => Err(format!(
                    "{what} is one of {}, written as its label; got {v}",
                    labels.join(", ")
                )),
            };
        }
        let (unit, boolean) = self.unit(slot);
        convert(value, unit, boolean, what)
    }
}

/// `value` in `unit`, for something called `what`. A value with no unit
/// where a known one is due, or one of another dimension, is refused; a
/// bool only goes where there is no unit.
fn convert(value: &Val, unit: &str, boolean: bool, what: &str) -> Result<f64, String> {
    match value {
        Val::Text(t) => Err(format!(
            "{what} is a value{}, not a label; got {t:?}",
            if unit.is_empty() {
                String::new()
            } else {
                format!(" in {unit}")
            }
        )),
        Val::Bool(b) => {
            if unit.is_empty() {
                Ok(f64::from(*b))
            } else {
                Err(format!("{what} is in {unit}, not on or off; got {value}"))
            }
        }
        Val::Number(n) => match dimension(unit) {
            Some((dim, _)) => Err(format!(
                "{what} is {dim} in {unit}: write the value with its unit, {unit}({})",
                number(*n)
            )),
            None if boolean && *n != 0.0 && *n != 1.0 => Err(format!(
                "{what} is on or off: write True or False, not {}",
                number(*n)
            )),
            None => Ok(*n),
        },
        Val::Quantity(v, u) => {
            let (dim, k) = dimension(u).expect("a quantity's unit is known");
            if unit.is_empty() {
                return Err(format!(
                    "{what} has no unit: write the number alone, not {value}"
                ));
            }
            match dimension(unit) {
                Some((d, to)) if d == dim => Ok(v * k / to),
                Some((d, _)) => Err(format!("{what} is {d} in {unit}; {value} is {dim}")),
                None => Err(format!(
                    "{what} is in {unit}, which an experiment has no quantity for: write the number in {unit} alone"
                )),
            }
        }
    }
}

fn condition(plant: &Plant, cond: &Cond) -> Result<Condition, ExperimentError> {
    Ok(match cond {
        Cond::All(cs) => Condition::All(
            cs.iter()
                .map(|c| condition(plant, c))
                .collect::<Result<_, _>>()?,
        ),
        Cond::Any(cs) => Condition::Any(
            cs.iter()
                .map(|c| condition(plant, c))
                .collect::<Result<_, _>>()?,
        ),
        Cond::Not(c) => Condition::Not(Box::new(condition(plant, c)?)),
        Cond::Compare {
            what,
            how,
            a,
            b,
            at,
        } => {
            let fail = |m: String| ExperimentError::new(at, m);
            let (slot, minus) = match what {
                Operand::One(t) => (plant.slot(t, Use::Read).map_err(fail)?, None),
                Operand::Difference(x, y) => {
                    let x_slot = plant.slot(x, Use::Read).map_err(fail)?;
                    let y_slot = plant.slot(y, Use::Read).map_err(fail)?;
                    let (ux, _) = plant.unit(&x_slot);
                    let (uy, _) = plant.unit(&y_slot);
                    if ux != uy {
                        return Err(fail(format!(
                            "{x} is in {} and {y} in {}: a difference is of two values in one unit",
                            if ux.is_empty() { "no unit" } else { ux },
                            if uy.is_empty() { "no unit" } else { uy }
                        )));
                    }
                    (x_slot, Some(y_slot))
                }
            };
            let (unit, boolean) = plant.unit(&slot);
            let boolean = boolean && minus.is_none();
            let one = |v: &Val| {
                if minus.is_none() {
                    plant.value(v, &slot, &what.to_string()).map_err(fail)
                } else {
                    convert(v, unit, boolean, &what.to_string()).map_err(fail)
                }
            };
            let a = one(a)?;
            // A tolerance is a difference, never a label.
            let b = match (how, b) {
                (Compare::Equal, Some(t)) => Some(
                    convert(t, unit, false, &format!("the tolerance on {what}")).map_err(fail)?,
                ),
                (_, b) => b.as_ref().map(one).transpose()?,
            };
            match minus {
                None => match how {
                    Compare::Above => Condition::Above { slot, level: a },
                    Compare::Below => Condition::Below { slot, level: a },
                    Compare::Within => Condition::Within {
                        slot,
                        low: a,
                        high: b.unwrap_or(a),
                    },
                    Compare::Equal => Condition::Equal {
                        slot,
                        value: a,
                        tolerance: b.unwrap_or(0.0),
                    },
                },
                Some(minus) => {
                    let (low, high) = match how {
                        Compare::Above => (Some(a), None),
                        Compare::Below => (None, Some(a)),
                        Compare::Within => (Some(a), b),
                        Compare::Equal => {
                            let t = b.unwrap_or(0.0);
                            (Some(a - t), Some(a + t))
                        }
                    };
                    Condition::Difference {
                        slot,
                        minus,
                        low,
                        high,
                    }
                }
            }
        }
    })
}

fn step(plant: &Plant, written: &Written) -> Result<Step, ExperimentError> {
    let fail = |m: String| ExperimentError::new(written.place(), m);
    Ok(match &written.step {
        Draft::Set { target, value } => {
            let slot = plant.slot(target, Use::Command).map_err(fail)?;
            let value = plant
                .value(value, &slot, &target.to_string())
                .map_err(fail)?;
            Step::Set { slot, value }
        }
        Draft::Wait { seconds } => Step::Wait { seconds: *seconds },
        Draft::Until {
            condition: c,
            timeout,
            optional,
        } => Step::Until {
            condition: condition(plant, c)?,
            timeout: *timeout,
            on_timeout: if *optional {
                OnTimeout::Continue
            } else {
                OnTimeout::Fail
            },
        },
        Draft::Expect {
            condition: c,
            name,
            fatal,
        } => Step::Expect {
            name: name.clone().unwrap_or_else(|| c.to_string()),
            condition: condition(plant, c)?,
            on_fail: if *fatal {
                OnFail::Stop
            } else {
                OnFail::Continue
            },
        },
        Draft::Hold {
            condition: c,
            seconds,
            name,
            fatal,
        } => Step::Hold {
            name: name.clone().unwrap_or_else(|| c.to_string()),
            condition: condition(plant, c)?,
            seconds: *seconds,
            on_fail: if *fatal {
                OnFail::Stop
            } else {
                OnFail::Continue
            },
        },
        Draft::Mark { text } => Step::Mark { text: text.clone() },
    })
}

impl Experiment {
    /// The plant's root sheet: relative to the experiment's directory.
    pub fn plant_path(&self) -> PathBuf {
        self.file
            .parent()
            .unwrap_or(Path::new("."))
            .join(&self.plant)
    }

    /// The control file: relative to the experiment's directory.
    pub fn control_path(&self) -> Option<PathBuf> {
        self.control
            .as_ref()
            .map(|c| self.file.parent().unwrap_or(Path::new(".")).join(c))
    }

    /// Builds the plant, compiles it with this experiment's settings and
    /// resolves every step, refusing whatever does not fit at the line that
    /// wrote it.
    pub fn prepare(&self, overrides: &Overrides) -> Result<Prepared, ExperimentError> {
        let plant_path = self.plant_path();
        let built = pf_build::load(&plant_path, self.config.clone(), &[]).map_err(|e| {
            ExperimentError::new(
                &self.at,
                format!("the plant {} does not build: {e}", plant_path.display()),
            )
        })?;
        self.prepare_with(built, overrides)
    }

    /// As [`prepare`](Experiment::prepare), on a plant already built from
    /// [`plant_path`](Experiment::plant_path) and the experiment's config.
    pub fn prepare_with(
        &self,
        built: Built,
        overrides: &Overrides,
    ) -> Result<Prepared, ExperimentError> {
        let plant_path = self.plant_path();
        let electrical = overrides.electrical.unwrap_or(self.electrical);
        let pace = overrides.pace.unwrap_or(self.pace);
        let mut options = Options {
            electrical,
            dt: self.dt,
            ..Options::default()
        };
        let failed = |e: crate::Error| ExperimentError::new(&self.at, e.to_string());
        let probe = compile(&built, &options).map_err(failed)?;
        let names = Names::new(&built, &probe.view);
        options.start = self.settings(&self.start, true, &probe, &names)?;
        options.params = self.settings(&self.params, false, &probe, &names)?;
        let compiled = compile(&built, &options).map_err(failed)?;
        let control_path = self.control_path();
        let control = match &control_path {
            None => None,
            Some(path) => {
                let drafts = control::evaluate(path)?;
                let plant = Plant {
                    layout: compiled
                        .bus
                        .slots
                        .iter()
                        .map(|s| (s.name.as_str(), s))
                        .collect(),
                    names: &names,
                    control: None,
                };
                let slot = |t: &Target, command: bool| {
                    plant.slot(t, if command { Use::Command } else { Use::Read })
                };
                Some((
                    control::resolve(&drafts, &plant.layout, &compiled.signals, &slot)?,
                    drafts.iter().map(|d| d.at.clone()).collect::<Vec<_>>(),
                ))
            }
        };
        let ctl_slots: Vec<pf_bus::Slot> = control
            .iter()
            .flat_map(|(c, _)| c.loops.iter().flat_map(|l| l.slots()))
            .collect();
        let sequence;
        let mut record_prefixes = Vec::new();
        {
            let plant = Plant {
                layout: compiled
                    .bus
                    .slots
                    .iter()
                    .chain(&ctl_slots)
                    .map(|s| (s.name.as_str(), s))
                    .collect(),
                names: &names,
                control: control.as_ref().map(|(c, _)| c),
            };
            let steps = |list: &[Written]| -> Result<Vec<Step>, ExperimentError> {
                list.iter().map(|w| step(&plant, w)).collect()
            };
            sequence = if self.has_sequence || !self.always.is_empty() {
                Some(Sequence {
                    name: self.name.clone(),
                    doc: self.doc.clone().unwrap_or_default(),
                    steps: steps(&self.steps)?,
                    finally: steps(&self.always)?,
                })
            } else {
                None
            };
            match &self.record {
                Record::All => {}
                Record::Signals => {
                    record_prefixes = vec!["sim/".into(), "sig/".into()];
                    if control.is_some() {
                        record_prefixes.insert(1, "ctl/".into());
                    }
                }
                Record::Only(targets) => {
                    record_prefixes.push("sim/".into());
                    for t in targets {
                        let prefix = match t {
                            Target::Signal(tag) => {
                                let p = format!("sig/{tag}.");
                                if !plant.layout.keys().any(|k| k.starts_with(&p)) {
                                    return Err(ExperimentError::new(
                                        &self.at,
                                        format!("record: the plant has no signal {tag}"),
                                    ));
                                }
                                p
                            }
                            Target::Loop(name, _) if plant.control.is_some() => {
                                plant
                                    .slot(&Target::Loop(name.clone(), "state".into()), Use::Read)
                                    .map_err(|m| {
                                        ExperimentError::new(&self.at, format!("record: {m}"))
                                    })?;
                                format!("ctl/{name}.")
                            }
                            t => plant.slot(t, Use::Read).map_err(|m| {
                                ExperimentError::new(&self.at, format!("record: {m}"))
                            })?,
                        };
                        record_prefixes.push(prefix);
                    }
                }
            }
        }
        let record = ExperimentRecord {
            name: self.name.clone(),
            file: self.file.display().to_string(),
            doc: self.doc.clone(),
            plant: plant_path.display().to_string(),
            config: self.config.clone(),
            electrical,
            start: options.start.clone(),
            params: options.params.clone(),
            dt: self.dt,
            pace,
            record: record_prefixes,
            steps: self.steps.iter().map(Written::place).collect(),
            finally: self.always.iter().map(Written::place).collect(),
            control: control_path.map(|p| p.display().to_string()),
            loops: control
                .as_ref()
                .map(|(_, at)| at.clone())
                .unwrap_or_default(),
        };
        Ok(Prepared {
            record,
            built,
            compiled,
            options,
            sequence,
            control: control.map(|(c, _)| c),
        })
    }

    /// Start values or parameters by instance path and variable, in the
    /// unit the model states.
    fn settings(
        &self,
        list: &[Setting],
        start: bool,
        probe: &Compiled,
        names: &Names,
    ) -> Result<BTreeMap<String, BTreeMap<String, f64>>, ExperimentError> {
        let classes = crate::library::classes();
        let what = if start { "start" } else { "params" };
        let mut out: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
        for s in list {
            let fail = |m: String| {
                ExperimentError::new(&self.at, format!("{what} {}.{}: {m}", s.name, s.variable))
            };
            let path = names.path(&s.name).map_err(fail)?;
            let behaviours: Vec<&crate::library::Class> = probe
                .report
                .simulated
                .iter()
                .filter(|b| b.instance == path)
                .filter_map(|b| classes.get(&b.class))
                .collect();
            if behaviours.is_empty() {
                return Err(fail(format!(
                    "{} is not simulated{}",
                    s.name,
                    if probe.report.electrical == Electrical::Off {
                        " in the fluid model"
                    } else {
                        ""
                    }
                )));
            }
            let has = |c: &crate::library::Class| {
                if start {
                    c.variables.contains(&s.variable)
                } else {
                    c.parameters.contains(&s.variable)
                }
            };
            // Of a part's behaviours, the one that solves a coordinate, else
            // the first that has the variable: a cylinder's stroke is its
            // mechanical side's, which its fluid side only reads.
            let found = (behaviours.iter())
                .find(|c| start && crate::mechanism::coordinate(&c.name, &s.variable))
                .or_else(|| behaviours.iter().find(|c| has(c)));
            let Some(class) = found else {
                let offered: BTreeSet<&String> = behaviours
                    .iter()
                    .flat_map(|c| if start { &c.variables } else { &c.parameters })
                    .collect();
                return Err(fail(format!(
                    "{} has no {} {}: it has {}",
                    s.name,
                    if start { "variable" } else { "parameter" },
                    s.variable,
                    offered.into_iter().cloned().collect::<Vec<_>>().join(", ")
                )));
            };
            // A pivot's angle or a cylinder's stroke is no state but a
            // coordinate the compile solves the mechanism's pose from.
            let coordinate = start && crate::mechanism::coordinate(&class.name, &s.variable);
            if start && !coordinate && !class.states.contains(&s.variable) {
                return Err(fail(format!(
                    "{} computes {} from what it integrates, so a start value would not hold; start one of {}",
                    s.name,
                    s.variable,
                    class.states.iter().cloned().collect::<Vec<_>>().join(", ")
                )));
            }
            let unit = class
                .units
                .get(&s.variable)
                .map(String::as_str)
                .unwrap_or("");
            let label = format!("{}.{}", s.name, s.variable);
            let value = match (&s.value, dimension(unit)) {
                // A unit the experiment has no quantity for takes the number
                // as the model states it.
                (Val::Number(n), None) => *n,
                (v, _) => convert(v, unit, false, &label).map_err(fail)?,
            };
            out.entry(path)
                .or_default()
                .insert(s.variable.clone(), value);
        }
        Ok(out)
    }
}

/// The rows of `signals.json` that carry a command down to a channel, and
/// those that carry a reading up to a signal.
pub fn split_signals(rows: &[pf_bus::Row]) -> (Vec<pf_bus::Row>, Vec<pf_bus::Row>) {
    rows.iter()
        .cloned()
        .partition(|r| r.from.starts_with("sig/"))
}

/// The rows of `io.json` that carry a channel's command down to the model's
/// inputs, and those that carry what the model and the world did up to the
/// channels. Run apart, around the control loops, they let a loop read
/// this tick's state and command the next step in the same tick.
pub fn split_io(rows: &[pf_bus::Row]) -> (Vec<pf_bus::Row>, Vec<pf_bus::Row>) {
    rows.iter()
        .cloned()
        .partition(|r| r.to.starts_with("model/"))
}

impl Prepared {
    /// Writes the run's tables into `dir`: the compiled plant, `index.html`
    /// and `design.json` for the viewer, `signals-down.json` and
    /// `signals-up.json`, `sequence.json` when there is a sequence, and
    /// `experiment.json`; a `result.json` from an earlier run is removed.
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        self.compiled.write(dir)?;
        let json = |name: &str, text: String| std::fs::write(dir.join(name), text + "\n");
        let html =
            pf_build::render_html_against(&self.built, None).map_err(std::io::Error::other)?;
        std::fs::write(dir.join("index.html"), html)?;
        json("design.json", serde_json::to_string_pretty(&self.built)?)?;
        // The bus as the run lays it out, with the loops' slots.
        json(
            "bus.json",
            serde_json::to_string_pretty(&self.layout(self.record.pace))?,
        )?;
        let (down, up) = split_signals(&self.compiled.signals);
        json("signals-down.json", serde_json::to_string_pretty(&down)?)?;
        json("signals-up.json", serde_json::to_string_pretty(&up)?)?;
        let (down, up) = split_io(&self.compiled.io);
        json("io-down.json", serde_json::to_string_pretty(&down)?)?;
        json("io-up.json", serde_json::to_string_pretty(&up)?)?;
        match &self.control {
            Some(c) => json("control.json", serde_json::to_string_pretty(c)?)?,
            None => {
                let _ = std::fs::remove_file(dir.join("control.json"));
            }
        }
        // A result is the run's to write; one left from an earlier run in
        // this directory would be read as this run's.
        let _ = std::fs::remove_file(dir.join("result.json"));
        match &self.sequence {
            Some(s) => json("sequence.json", serde_json::to_string_pretty(s)?)?,
            None => {
                let _ = std::fs::remove_file(dir.join("sequence.json"));
            }
        }
        json(
            "experiment.json",
            serde_json::to_string_pretty(&self.record)?,
        )?;
        Ok(())
    }

    /// The bus layout with `sim/pace` starting at `pace`, the slots of every
    /// control loop ([`pf_ops::Loop::slots`]) between the `sim/` slots and
    /// the signals, and, where there is a sequence, [`pf_ops::STEP_SLOT`]
    /// for its player to show the step it is on.
    pub fn layout(&self, pace: f64) -> Layout {
        let mut layout = self.compiled.bus.clone();
        for s in &mut layout.slots {
            if s.name == "sim/pace" {
                s.initial = pace;
            }
        }
        if let Some(c) = &self.control {
            // Between the simulation's own slots and the signals.
            let at = layout
                .slots
                .iter()
                .position(|s| !s.name.starts_with("sim/"))
                .unwrap_or(layout.slots.len());
            let slots: Vec<pf_bus::Slot> = c.loops.iter().flat_map(|l| l.slots()).collect();
            layout.slots.splice(at..at, slots);
        }
        if self.sequence.is_some() {
            let at = layout
                .slots
                .iter()
                .position(|s| s.name.as_str() > pf_ops::STEP_SLOT || !s.name.starts_with("sim/"))
                .unwrap_or(layout.slots.len());
            layout.slots.insert(
                at,
                pf_bus::Slot {
                    name: pf_ops::STEP_SLOT.to_owned(),
                    kind: Kind::Real,
                    unit: String::new(),
                    initial: -1.0,
                    doc: "the step of sequence.json under way; steps then finally, from 0".into(),
                },
            );
        }
        layout
    }
}
