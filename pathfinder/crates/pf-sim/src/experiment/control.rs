//! A control file: the loops that run beside a plant, written in Starlark
//! as `control.star` beside the plant, read like an experiment is.
//!
//! A loop is neither hardware nor an experiment: the sheets say what is
//! built and wired, an experiment what one run does, and the loops are what
//! the machine's controller does on every run, simulated or on the real
//! fieldbus. So they are a file of their own, which every experiment of the
//! plant names with `experiment(..., control = "../control.star")`. Its
//! globals are [`loop`](definitions) and the units an experiment has; it
//! loads nothing and knows no state.
//!
//! [`evaluate`] runs the file and keeps each `loop(...)` with its line;
//! [`resolve`] checks every loop against the compiled bus and makes the
//! [`pf_ops::Control`] table `pf bus control` runs. Every refusal names the
//! line of the loop: an unknown tag, a measurement that is a command or a
//! drive that is a reading, a gain whose units are not the drive's per the
//! measurement's, a setpoint not in the measurement's unit, a pulse drive
//! that is not on or off.
//!
//! Signals are named by tag, as an experiment names them, `measure =
//! "ZT-1"`, or as a value, `signal("ZT-1")`. That follows the experiments'
//! precedent rather than the sheets' "values, not names in strings": an
//! experiment and a control file are evaluated apart from the design, so a
//! tag is the only handle on a signal they have, and each is checked
//! against the compiled bus at the line it was written. A better API would
//! give a control file the design's values: the transducer instance itself
//! (`measure = ZT_1.position`) and the valve's command input (`drive =
//! YV_1.command`), which needs the design evaluated into the control file's
//! module, and a signal to be a value the design exports, its channel, unit
//! and range with it, so that the unit check, the 4–20 mA guard and the
//! output range come from the parts instead of from the compiled tables.
//!
//! An example, for a boom cylinder's position:
//!
//! ```python
//! """The loops of ARM-1."""
//!
//! loop(
//!     "boom",
//!     measure = "ZT-1",           # mm, from a 4-20 mA transducer
//!     drive = "YV-1",             # V, the proportional valve's command
//!     kp = V(2) / mm(10),         # 0.2 V per mm of error
//!     ti = s(1.5),
//!     low = V(-10),
//!     high = V(10),
//!     rate = mm(100) / s(1),
//!     deadband = V(0.4),
//!     safe = V(0),
//!     setpoint = mm(300),
//! )
//! ```

// starlark_module wraps each global in a function of many arguments.
#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{anyhow, bail, ensure};
use pf_bus::{Kind, Row, Slot};
use pf_ops::control::{Band, Pid};
use pf_ops::{Control, Loop};
use starlark::{
    any::ProvidesStaticType,
    environment::{Globals, GlobalsBuilder, LibraryExtension, Module},
    eval::Evaluator,
    starlark_module,
    syntax::{AstModule, Dialect},
    values::{none::NoneType, tuple::TupleRef, Value, ValueLike},
};

use super::values::{self, dimension, place, seconds, target, val, Ratio};
use super::{ExperimentError, Target, Val};

/// A loop as written, its names not yet looked up.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub doc: String,
    /// Where `loop(...)` was called.
    pub at: String,
    pub measure: Target,
    pub drive: Target,
    /// The gain, as written: drive per measurement.
    pub kp: (f64, &'static str, &'static str),
    pub ti: Option<f64>,
    pub td: f64,
    pub tf: Option<f64>,
    pub low: Option<Val>,
    pub high: Option<Val>,
    pub rate: Option<(f64, &'static str, &'static str)>,
    pub deadband: Option<Val>,
    pub safe: Val,
    pub pulse: Option<f64>,
    pub valid: Option<(Val, Val)>,
    pub setpoint: Val,
    pub enabled: bool,
}

#[derive(Debug, Default, ProvidesStaticType)]
struct Store {
    loops: RefCell<Vec<Draft>>,
}

/// The globals a control file runs with: Starlark's own, `struct`,
/// `print`, `loop`, `signal` and the units.
pub fn globals() -> Globals {
    GlobalsBuilder::extended_by(&[LibraryExtension::StructType, LibraryExtension::Print])
        .with(definitions)
        .with(values::units)
        .build()
}

/// Reads and runs the control file at `path`.
pub fn evaluate(path: &Path) -> Result<Vec<Draft>, ExperimentError> {
    let file = path.display().to_string();
    let source =
        std::fs::read_to_string(path).map_err(|e| ExperimentError::new(&file, e.to_string()))?;
    evaluate_source(path, &source)
}

/// Runs `source` as the control file at `path`.
pub fn evaluate_source(path: &Path, source: &str) -> Result<Vec<Draft>, ExperimentError> {
    let file = path.display().to_string();
    let ast = AstModule::parse(&file, source.to_owned(), &Dialect::Standard)
        .map_err(|e| ExperimentError::starlark(e, &file))?;
    let globals = globals();
    let store = Store::default();
    Module::with_temp_heap(|module| -> Result<(), ExperimentError> {
        let mut eval = Evaluator::new(&module);
        eval.extra = Some(&store);
        eval.eval_module(ast, &globals)
            .map_err(|e| ExperimentError::starlark(e, &file))?;
        Ok(())
    })?;
    let loops = store.loops.into_inner();
    if loops.is_empty() {
        return Err(ExperimentError::new(
            &file,
            "a control file declares its loops with loop(name, measure = ..., drive = ..., ...); this one has none",
        ));
    }
    Ok(loops)
}

fn ratio(v: Value, what: &str, example: &str) -> anyhow::Result<(f64, &'static str, &'static str)> {
    match v.downcast_ref::<Ratio>() {
        Some(r) if r.value.is_finite() => Ok((r.value, r.per, r.of)),
        _ => bail!(
            "{what} is one quantity per another, such as {example}; got {} {v}",
            v.get_type()
        ),
    }
}

fn opt(v: Option<Value>) -> Option<Value> {
    v.filter(|v| !v.is_none())
}

#[starlark_module]
fn definitions(builder: &mut GlobalsBuilder) {
    /// Declare a control loop: what it measures, what it drives and how.
    ///
    /// The loop is one chain of blocks: a guard on the measurement, a rate
    /// limit on the setpoint, a PID, a deadband compensation, the output
    /// limits, and a pulse output for a drive that is on or off. Every
    /// value carries its unit and is checked against the signal it meets:
    /// the gain is the drive's unit per the measurement's.
    ///
    /// # Arguments
    ///
    /// * `name`: the loop's name, as its slots `ctl/<name>.*` and an
    ///   experiment's `loop("<name>")` have it.
    /// * `measure`: the signal it reads, by tag or `signal(...)`.
    /// * `drive`: the signal it commands, by tag or `signal(...)`.
    /// * `kp`: the proportional gain, drive per measurement: `V(2) /
    ///   mm(10)`; negative for a loop whose drive must rise as the
    ///   measurement does (a vent on a pressure).
    /// * `ti`: the integral time, a time; no integral when absent.
    /// * `td`: the derivative time, a time; on the measurement, none when
    ///   absent.
    /// * `tf`: the derivative's filter time; `td / 10` by default.
    /// * `low`, `high`: the output's limits, in the drive's unit; for a
    ///   pulse drive a duty, `percent(0)` and `percent(100)` by default.
    /// * `rate`: how fast the setpoint may move: `mm(100) / s(1)`.
    /// * `deadband`: the drive's deadband to jump over, in its unit.
    /// * `safe`: what the drive is set to when the loop is disabled or
    ///   trips: required, as a loop that has no safe state must not run.
    /// * `pulse`: for an on/off drive, the cycle a duty is pulsed over.
    /// * `valid`: the raw channel's band, `(mA(3.8), mA(20.5))`; a
    ///   measurement through a 4–20 mA channel is guarded to NAMUR NE 43's
    ///   3.6 to 21 mA when none is given.
    /// * `setpoint`: the setpoint it starts with, in the measurement's
    ///   unit.
    /// * `enabled`: whether it starts running; `False` by default.
    /// * `doc`: what the loop is for.
    ///
    /// Examples:
    ///
    /// ```python
    /// loop("boom", measure = "ZT-1", drive = "YV-1", kp = V(2) / mm(10),
    ///      ti = s(1.5), low = V(-10), high = V(10), safe = V(0), setpoint = mm(300))
    /// ```
    fn r#loop<'v>(
        name: &str,
        #[starlark(require = named)] measure: Value<'v>,
        #[starlark(require = named)] drive: Value<'v>,
        #[starlark(require = named)] kp: Value<'v>,
        #[starlark(require = named)] safe: Value<'v>,
        #[starlark(require = named)] setpoint: Value<'v>,
        #[starlark(require = named)] ti: Option<Value<'v>>,
        #[starlark(require = named)] td: Option<Value<'v>>,
        #[starlark(require = named)] tf: Option<Value<'v>>,
        #[starlark(require = named)] low: Option<Value<'v>>,
        #[starlark(require = named)] high: Option<Value<'v>>,
        #[starlark(require = named)] rate: Option<Value<'v>>,
        #[starlark(require = named)] deadband: Option<Value<'v>>,
        #[starlark(require = named)] pulse: Option<Value<'v>>,
        #[starlark(require = named)] valid: Option<Value<'v>>,
        #[starlark(require = named, default = false)] enabled: bool,
        #[starlark(require = named, default = "")] doc: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let (at, _) = place(eval);
        let store = eval
            .extra
            .and_then(|e| e.downcast_ref::<Store>())
            .ok_or_else(|| anyhow!("the control evaluator's state is missing"))?;
        if let Some(other) = store.loops.borrow().iter().find(|l| l.name == name) {
            bail!("there is a loop {name:?} already, at {}", other.at);
        }
        let td = match opt(td) {
            Some(v) => seconds(v, "td")?,
            None => 0.0,
        };
        let valid = match opt(valid) {
            None => None,
            Some(v) => {
                let t = TupleRef::from_value(v)
                    .filter(|t| t.len() == 2)
                    .ok_or_else(|| {
                        anyhow!("valid is the raw channel's band, (low, high): (mA(3.8), mA(20.5))")
                    })?;
                Some((val(t.content()[0])?, val(t.content()[1])?))
            }
        };
        let draft = Draft {
            name: name.to_owned(),
            doc: doc.to_owned(),
            at,
            measure: target(measure)?,
            drive: target(drive)?,
            kp: ratio(kp, "kp", "V(2) / mm(10)")?,
            ti: opt(ti).map(|v| seconds(v, "ti")).transpose()?,
            td,
            tf: opt(tf).map(|v| seconds(v, "tf")).transpose()?,
            low: opt(low).map(val).transpose()?,
            high: opt(high).map(val).transpose()?,
            rate: opt(rate)
                .map(|v| ratio(v, "rate", "mm(100) / s(1)"))
                .transpose()?,
            deadband: opt(deadband).map(val).transpose()?,
            safe: val(safe)?,
            pulse: opt(pulse).map(|v| seconds(v, "pulse")).transpose()?,
            valid,
            setpoint: val(setpoint)?,
            enabled,
        };
        if let Some(ti) = draft.ti {
            ensure!(
                ti > 0.0,
                "ti is a time longer than nothing; leave it out for no integral"
            );
        }
        store.loops.borrow_mut().push(draft);
        Ok(NoneType)
    }

    /// A signal by its tag, as a value; a tag string means the same.
    fn signal<'v>(tag: &str, heap: starlark::values::Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(heap.alloc(values::Handle(Target::Signal(tag.to_owned()))))
    }
}

/// The factor from a unit to the slot's unit, both of one dimension, for
/// `what`.
fn factor(written: &str, slot: &str, what: &str) -> Result<f64, String> {
    let (dim, k) = dimension(written).expect("a written unit is known");
    match dimension(slot) {
        Some((d, to)) if d == dim => Ok(k / to),
        // A slot with no unit is a fraction of its span, a valve's spool
        // from -1 to 1 or a drive's reference from 0 to 1: a percent
        // writes it, `kp = percent(2) / mm(1)`.
        None if slot.is_empty() && written == "%" => Ok(k),
        Some((d, _)) => Err(format!("{what} is {d} in {slot}; {written} is {dim}")),
        None if slot.is_empty() => Err(format!("{what} has no unit, and {written} is {dim}")),
        None => Err(format!(
            "{what} is in {slot}, which has no quantity to write it in"
        )),
    }
}

/// The unit a loop's drive is in for its numbers: a pulse drive's duty is a
/// fraction.
const DUTY: &str = "%";

/// A value for a slot in `unit`: a quantity converted, or a bare number
/// where the unit has no quantity, or a bool where there is no unit.
fn value(v: &Val, unit: &str, what: &str) -> Result<f64, String> {
    match v {
        Val::Quantity(x, u) => Ok(x * factor(u, unit, what)?),
        Val::Number(n) if dimension(unit).is_none() => Ok(*n),
        Val::Bool(b) if unit.is_empty() => Ok(f64::from(u8::from(*b))),
        _ => Err(match dimension(unit) {
            Some((dim, _)) => format!("{what} is {dim} in {unit}: write it with its unit; got {v}"),
            None => format!("{what} is a number; got {v}"),
        }),
    }
}

/// Every draft checked against the compiled bus, as the table the control
/// participant runs. `signals` are the scaling rows, which say which raw
/// channel a measurement comes from.
pub fn resolve(
    drafts: &[Draft],
    layout: &BTreeMap<&str, &Slot>,
    signals: &[Row],
    slot: &dyn Fn(&Target, bool) -> Result<String, String>,
) -> Result<Control, ExperimentError> {
    let mut loops = Vec::new();
    for d in drafts {
        let fail = |m: String| ExperimentError::new(&d.at, format!("loop {}: {m}", d.name));
        for (t, what) in [(&d.measure, "measure"), (&d.drive, "drive")] {
            if !matches!(t, Target::Signal(_)) {
                return Err(fail(format!(
                    "{what} is a signal, what a controller reads or commands on the fieldbus; {t} is not one"
                )));
            }
        }
        let measure = slot(&d.measure, false).map_err(|m| fail(format!("measure: {m}")))?;
        let drive = slot(&d.drive, true).map_err(|m| fail(format!("drive: {m}")))?;
        let unit = layout[measure.as_str()].unit.clone();
        if layout[measure.as_str()].kind != Kind::Real {
            return Err(fail(format!(
                "measure: {} is on or off, not a measurement a PID closes on",
                d.measure
            )));
        }
        let drive_slot = layout[drive.as_str()];
        let onoff = drive_slot.kind == Kind::Bool;
        match (onoff, d.pulse) {
            (true, None) => {
                return Err(fail(format!(
                    "drive: {} is on or off: give the cycle to pulse it over, pulse = s(2)",
                    d.drive
                )))
            }
            (false, Some(_)) => {
                return Err(fail(format!(
                    "pulse: {} takes a value in {}, not on or off: leave pulse out",
                    d.drive,
                    if drive_slot.unit.is_empty() {
                        "no unit"
                    } else {
                        &drive_slot.unit
                    }
                )))
            }
            _ => {}
        }
        // The unit the loop's output numbers are written against.
        let out_unit = if onoff {
            DUTY
        } else {
            drive_slot.unit.as_str()
        };
        let out = |v: &Val, what: &str| -> Result<f64, ExperimentError> {
            let x = value(v, out_unit, what).map_err(fail)?;
            // A duty is kept as a fraction.
            Ok(if onoff { x * 1e-2 } else { x })
        };
        let (k, per, of) = d.kp;
        let kp = k * factor(per, out_unit, "kp's numerator, the drive,").map_err(fail)?
            / factor(of, &unit, "kp's denominator, the measurement,").map_err(fail)?
            * if onoff { 1e-2 } else { 1.0 };
        let rate = match d.rate {
            None => None,
            Some((r, per, of)) => {
                let time = dimension(of).map(|(d, _)| d);
                if time != Some("a time") {
                    return Err(fail(format!(
                        "rate is the measurement per time, such as mm(100) / s(1); its denominator is {of}"
                    )));
                }
                Some(
                    r * factor(per, &unit, "rate's numerator, the measurement,").map_err(fail)?
                        / dimension(of).expect("a time").1,
                )
            }
        };
        let (low, high) = match (&d.low, &d.high, onoff) {
            (None, None, true) => (0.0, 1.0),
            (Some(l), Some(h), _) => (out(l, "low")?, out(h, "high")?),
            _ => {
                return Err(fail(format!(
                    "give both output limits, low and high, in {}",
                    if out_unit.is_empty() {
                        "the drive's unit"
                    } else {
                        out_unit
                    }
                )))
            }
        };
        let safe = if onoff {
            match d.safe {
                Val::Bool(b) => f64::from(u8::from(b)),
                _ => {
                    return Err(fail(format!(
                        "safe: {} is on or off: its safe state is True or False, not {}",
                        d.drive, d.safe
                    )))
                }
            }
        } else {
            out(&d.safe, "safe")?
        };
        let deadband = match &d.deadband {
            Some(v) => out(v, "deadband")?,
            None => 0.0,
        };
        let setpoint = value(&d.setpoint, &unit, "setpoint").map_err(fail)?;
        // The raw channel the measurement is scaled from.
        let channel = signals
            .iter()
            .find(|r| r.to == measure)
            .map(|r| r.from.clone());
        let valid = match (&d.valid, &channel) {
            (Some(_), None) => {
                return Err(fail(format!(
                    "valid: {} is read from no channel this plant scales, so there is nothing raw to guard",
                    d.measure
                )))
            }
            (Some((lo, hi)), Some(ch)) => {
                let cu = &layout[ch.as_str()].unit;
                Some(Band {
                    slot: ch.clone(),
                    low: value(lo, cu, "valid's low").map_err(fail)?,
                    high: value(hi, cu, "valid's high").map_err(fail)?,
                })
            }
            // NAMUR NE 43: a 4-20 mA signal below 3.6 mA or above 21 mA is
            // a failed transmitter or a broken or shorted loop.
            (None, Some(ch)) if layout[ch.as_str()].unit == "A" => Some(Band {
                slot: ch.clone(),
                low: 3.6e-3,
                high: 21e-3,
            }),
            (None, _) => None,
        };
        let l = Loop {
            name: d.name.clone(),
            doc: d.doc.clone(),
            measure,
            unit,
            drive,
            output_unit: if onoff {
                String::new()
            } else {
                drive_slot.unit.clone()
            },
            valid,
            pid: Pid {
                kp,
                ti: d.ti,
                td: d.td,
                tf: d.tf.unwrap_or(d.td / 10.0),
            },
            low,
            high,
            rate,
            deadband,
            safe,
            pulse: d.pulse,
            setpoint,
            enabled: d.enabled,
        };
        l.check().map_err(fail)?;
        loops.push(l);
    }
    let control = Control { loops };
    // Two loops on one drive would fight.
    for (i, a) in control.loops.iter().enumerate() {
        if let Some(b) = control.loops[..i].iter().find(|b| b.drive == a.drive) {
            return Err(ExperimentError::new(
                &drafts[i].at,
                format!(
                    "loop {}: loop {} drives {} already",
                    a.name, b.name, a.drive
                ),
            ));
        }
    }
    Ok(control)
}

/// A loop's attributes as an experiment has them, `loop("boom").setpoint`.
pub fn field_slot(
    control: &Control,
    name: &str,
    field: &str,
    command: bool,
) -> Result<String, String> {
    let Some(l) = control.loops.iter().find(|l| l.name == name) else {
        let names: Vec<&str> = control.loops.iter().map(|l| l.name.as_str()).collect();
        return Err(format!(
            "there is no loop {name}; the control file has {}",
            names.join(", ")
        ));
    };
    if !pf_ops::control::FIELDS.contains(&field) {
        return Err(format!(
            "loop {name} has no {field}: it has {}",
            pf_ops::control::FIELDS.join(", ")
        ));
    }
    if command && !matches!(field, "setpoint" | "enable") {
        return Err(format!(
            "loop {name}'s {field} is what the loop computes: command its setpoint or its enable"
        ));
    }
    Ok(l.slot(field))
}
