//! What an experiment file can call, and the values it makes.
//!
//! Every global here is documented for a reader of an experiment: the doc
//! comments are what an editor would show on hover.
// starlark_module wraps each global in a function of many arguments.
#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;

use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use starlark::{
    any::ProvidesStaticType,
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module, starlark_simple_value,
    values::{
        dict::DictRef, list::ListRef, none::NoneType, starlark_value, Heap, NoSerialize,
        StarlarkValue, Value, ValueLike,
    },
};

use crate::Electrical;

/// A unit an experiment writes, the dimension it measures and its factor to
/// SI.
pub(crate) fn dimension(unit: &str) -> Option<(&'static str, f64)> {
    Some(match unit {
        "s" => ("a time", 1.0),
        "ms" => ("a time", 1e-3),
        "Pa" => ("a pressure", 1.0),
        "bar" => ("a pressure", 1e5),
        "K" => ("a temperature", 1.0),
        "kg" => ("a mass", 1.0),
        "A" => ("a current", 1.0),
        "mA" => ("a current", 1e-3),
        "ohm" => ("a resistance", 1.0),
        "V" => ("a voltage", 1.0),
        "W" => ("a power", 1.0),
        "m3" => ("a volume", 1.0),
        "kg/s" => ("a mass flow", 1.0),
        "m" => ("a length", 1.0),
        "mm" => ("a length", 1e-3),
        "rad" => ("an angle", 1.0),
        "deg" => ("an angle", std::f64::consts::PI / 180.0),
        "%" => ("a fraction", 1e-2),
        "m/s" => ("a speed", 1.0),
        "rad/s" => ("a speed of rotation", 1.0),
        "rpm" => ("a speed of rotation", 2.0 * std::f64::consts::PI / 60.0),
        "Hz" => ("a frequency", 1.0),
        "m3/s" => ("a volume flow", 1.0),
        "l/min" => ("a volume flow", 1e-3 / 60.0),
        "N" => ("a force", 1.0),
        "kN" => ("a force", 1e3),
        "N.m" => ("a torque", 1.0),
        "kW" => ("a power", 1e3),
        _ => return None,
    })
}

/// A number with its unit, as written: `bar(3)` is 3 and `bar`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Quantity {
    pub value: f64,
    pub unit: &'static str,
}
starlark_simple_value!(Quantity);

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.unit, number(self.value))
    }
}

#[starlark_value(type = "quantity")]
impl<'v> StarlarkValue<'v> for Quantity {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
    fn minus(&self, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        Ok(heap.alloc(Quantity {
            value: -self.value,
            unit: self.unit,
        }))
    }
    fn mul(&self, other: Value<'v>, heap: Heap<'v>) -> Option<starlark::Result<Value<'v>>> {
        let k = plain(other)?;
        Some(Ok(heap.alloc(Quantity {
            value: self.value * k,
            unit: self.unit,
        })))
    }
    fn rmul(&self, other: Value<'v>, heap: Heap<'v>) -> Option<starlark::Result<Value<'v>>> {
        self.mul(other, heap)
    }
    /// `V(10) / mm(200)` is a ratio, a gain; `mm(10) / 2` a quantity.
    fn div(&self, other: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        if let Some(q) = other.downcast_ref::<Quantity>() {
            if q.value == 0.0 {
                return Err(starlark::Error::new_other(anyhow!(
                    "{self} / {q} divides by nothing"
                )));
            }
            return Ok(heap.alloc(Ratio {
                value: self.value / q.value,
                per: self.unit,
                of: q.unit,
            }));
        }
        match plain(other) {
            Some(k) if k != 0.0 && k.is_finite() => Ok(heap.alloc(Quantity {
                value: self.value / k,
                unit: self.unit,
            })),
            _ => Err(starlark::Error::new_other(anyhow!(
                "{self} is divided by a quantity, making a ratio such as V(10) / mm(200), or by a number; got {} {other}",
                other.get_type()
            ))),
        }
    }
}

/// One quantity per another, as written: `V(10) / mm(200)` is 0.05 volt per
/// millimetre, a gain; `mm(100) / s(1)` a rate.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Ratio {
    pub value: f64,
    /// The numerator's unit.
    pub per: &'static str,
    /// The denominator's unit.
    pub of: &'static str,
}
starlark_simple_value!(Ratio);

impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({}) / {}(1)", self.per, number(self.value), self.of)
    }
}

#[starlark_value(type = "ratio")]
impl<'v> StarlarkValue<'v> for Ratio {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
    fn minus(&self, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        Ok(heap.alloc(Ratio {
            value: -self.value,
            ..self.clone()
        }))
    }
    fn mul(&self, other: Value<'v>, heap: Heap<'v>) -> Option<starlark::Result<Value<'v>>> {
        let k = plain(other)?;
        Some(Ok(heap.alloc(Ratio {
            value: self.value * k,
            ..self.clone()
        })))
    }
    fn rmul(&self, other: Value<'v>, heap: Heap<'v>) -> Option<starlark::Result<Value<'v>>> {
        self.mul(other, heap)
    }
}

/// A plain number, int or float; `None` for anything else, a bool included.
fn plain(v: Value) -> Option<f64> {
    if !matches!(v.get_type(), "int" | "float") {
        return None;
    }
    v.to_json_value().ok()?.as_f64()
}

pub(crate) fn number(v: f64) -> String {
    let mut s = format!("{v}");
    if s.ends_with(".0") {
        s.truncate(s.len() - 2);
    }
    s
}

/// How deep the electrical domain is simulated, as a constant: `OFF`,
/// `IDEAL`, `RESISTIVE`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Depth(#[allocative(skip)] pub Electrical);
starlark_simple_value!(Depth);

impl fmt::Display for Depth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.as_str().to_uppercase())
    }
}

#[starlark_value(type = "electrical")]
impl<'v> StarlarkValue<'v> for Depth {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

/// What a run records, as a constant: `ALL` or `SIGNALS`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Recorded(pub bool);
starlark_simple_value!(Recorded);

impl fmt::Display for Recorded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0 { "ALL" } else { "SIGNALS" })
    }
}

#[starlark_value(type = "recorded")]
impl<'v> StarlarkValue<'v> for Recorded {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

/// Something on the plant a sequence reads or commands.
#[derive(Debug, Clone, PartialEq, Allocative)]
pub enum Target {
    /// A signal by tag: its `set` when commanded, its `actual` when read.
    Signal(String),
    /// What the model computes for an instance, by variable.
    Truth(String, String),
    /// What is done to an instance by hand, by variable.
    World(String, String),
    /// A control loop's slot, by loop and field.
    Loop(String, String),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Signal(tag) => f.write_str(tag),
            Target::Truth(name, var) => write!(f, "{name}.{var}"),
            Target::World(name, var) => write!(f, "{name}.{var} by hand"),
            Target::Loop(name, field) => write!(f, "loop {name}'s {field}"),
        }
    }
}

/// `truth("TK-101")` or `world("S1")`: an instance whose variables are read
/// as its attributes.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Thing {
    pub world: bool,
    pub name: String,
}
starlark_simple_value!(Thing);

impl fmt::Display for Thing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.world { "world" } else { "truth" };
        write!(f, "{what}({:?})", self.name)
    }
}

#[starlark_value(type = "instance")]
impl<'v> StarlarkValue<'v> for Thing {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        let name = self.name.clone();
        let var = attribute.to_owned();
        Some(heap.alloc(Handle(if self.world {
            Target::World(name, var)
        } else {
            Target::Truth(name, var)
        })))
    }
}

/// `loop("boom")`: a control loop, whose slots are its attributes:
/// `loop("boom").setpoint`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct LoopRef(pub String);
starlark_simple_value!(LoopRef);

impl fmt::Display for LoopRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "loop({:?})", self.0)
    }
}

#[starlark_value(type = "loop")]
impl<'v> StarlarkValue<'v> for LoopRef {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        Some(heap.alloc(Handle(Target::Loop(self.0.clone(), attribute.to_owned()))))
    }
}

/// One thing on the plant, as a value: `signal("PT-101")`,
/// `truth("TK-101").level`, `world("S1").closed`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Handle(pub Target);
starlark_simple_value!(Handle);

impl fmt::Display for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Target::Signal(tag) => write!(f, "signal({tag:?})"),
            Target::Truth(name, var) => write!(f, "truth({name:?}).{var}"),
            Target::World(name, var) => write!(f, "world({name:?}).{var}"),
            Target::Loop(name, field) => write!(f, "loop({name:?}).{field}"),
        }
    }
}

#[starlark_value(type = "handle")]
impl<'v> StarlarkValue<'v> for Handle {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
    // A handle is a key: `start` and `params` are keyed by them.
    fn write_hash(
        &self,
        hasher: &mut starlark::collections::StarlarkHasher,
    ) -> starlark::Result<()> {
        use std::hash::Hash;
        self.to_string().hash(hasher);
        Ok(())
    }
    fn sub(&self, other: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        match target(other) {
            Ok(b) => Ok(heap.alloc(Difference(self.0.clone(), b))),
            Err(e) => Err(starlark::Error::new_other(e)),
        }
    }
}

/// `a - b`: how far one value is from another.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Difference(pub Target, pub Target);
starlark_simple_value!(Difference);

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", Handle(self.0.clone()), Handle(self.1.clone()))
    }
}

#[starlark_value(type = "difference")]
impl<'v> StarlarkValue<'v> for Difference {}

/// What a condition is about: one value, or how far one is from another.
#[derive(Debug, Clone, PartialEq, Allocative)]
pub enum Operand {
    One(Target),
    Difference(Target, Target),
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operand::One(t) => write!(f, "{t}"),
            Operand::Difference(a, b) => write!(f, "{a} - {b}"),
        }
    }
}

/// A value as written: a number, a bool or a quantity.
#[derive(Debug, Clone, PartialEq, Allocative)]
pub enum Val {
    Number(f64),
    Bool(bool),
    Quantity(f64, &'static str),
    /// A state by its label, for a slot that is one of several:
    /// `"limited"`.
    Text(String),
}

impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Val::Number(v) => f.write_str(&number(*v)),
            Val::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Val::Quantity(v, u) => write!(f, "{} {u}", number(*v)),
            Val::Text(t) => write!(f, "{t:?}"),
        }
    }
}

/// How a comparison compares.
#[derive(Debug, Clone, Copy, PartialEq, Allocative)]
pub enum Compare {
    Above,
    Below,
    Within,
    Equal,
}

/// A condition as written, its names not yet looked up.
#[derive(Debug, Clone, PartialEq, Allocative)]
pub enum Cond {
    /// `what` compared with `a` (and `b` for `within`, the tolerance for
    /// `equal`); `at` is where it was written.
    Compare {
        what: Operand,
        how: Compare,
        a: Val,
        b: Option<Val>,
        at: String,
    },
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
}

impl fmt::Display for Cond {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cond::Compare {
                what, how, a, b, ..
            } => match (how, b) {
                (Compare::Above, _) => write!(f, "{what} > {a}"),
                (Compare::Below, _) => write!(f, "{what} < {a}"),
                (Compare::Within, Some(b)) => write!(f, "{what} within {a} .. {b}"),
                (Compare::Equal, Some(b)) if *b != Val::Number(0.0) => {
                    write!(f, "{what} = {a} ± {b}")
                }
                _ => write!(f, "{what} = {a}"),
            },
            Cond::All(cs) => join(f, cs, " and "),
            Cond::Any(cs) => join(f, cs, " or "),
            Cond::Not(c) => write!(f, "not ({c})"),
        }
    }
}

fn join(f: &mut fmt::Formatter<'_>, cs: &[Cond], by: &str) -> fmt::Result {
    for (i, c) in cs.iter().enumerate() {
        if i > 0 {
            f.write_str(by)?;
        }
        match c {
            Cond::All(_) | Cond::Any(_) => write!(f, "({c})")?,
            _ => write!(f, "{c}")?,
        }
    }
    Ok(())
}

/// A condition, as a value: combined with `&`, `|` and `~`.
#[derive(Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative)]
pub(crate) struct Condition(pub Cond);
starlark_simple_value!(Condition);

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "condition({})", self.0)
    }
}

fn condition(v: Value) -> anyhow::Result<Cond> {
    v.downcast_ref::<Condition>()
        .map(|c| c.0.clone())
        .ok_or_else(|| {
            anyhow!(
                "a condition is made by above, below, within or equal; got {}",
                v.get_type()
            )
        })
}

#[starlark_value(type = "condition")]
impl<'v> StarlarkValue<'v> for Condition {
    fn bit_and(&self, other: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let other = condition(other).map_err(starlark::Error::new_other)?;
        let mut all = match &self.0 {
            Cond::All(cs) => cs.clone(),
            c => vec![c.clone()],
        };
        all.push(other);
        Ok(heap.alloc(Condition(Cond::All(all))))
    }
    fn bit_or(&self, other: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let other = condition(other).map_err(starlark::Error::new_other)?;
        let mut any = match &self.0 {
            Cond::Any(cs) => cs.clone(),
            c => vec![c.clone()],
        };
        any.push(other);
        Ok(heap.alloc(Condition(Cond::Any(any))))
    }
    fn bit_not(&self, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        Ok(heap.alloc(Condition(Cond::Not(Box::new(self.0.clone())))))
    }
}

/// One step of a sequence as written, its names not yet looked up.
#[derive(Debug, Clone, PartialEq)]
pub enum Draft {
    Set {
        target: Target,
        value: Val,
    },
    Wait {
        seconds: f64,
    },
    Until {
        condition: Cond,
        timeout: f64,
        optional: bool,
    },
    Expect {
        condition: Cond,
        name: Option<String>,
        fatal: bool,
    },
    Hold {
        condition: Cond,
        seconds: f64,
        name: Option<String>,
        fatal: bool,
    },
    Mark {
        text: String,
    },
}

/// A step and where it was written: the line of the call, and the lines
/// that called the function it is in, innermost first.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub step: Draft,
    pub at: String,
    pub via: Vec<String>,
}

impl Written {
    /// Where, as a person reads it: `lox-fill.star:31`, or
    /// `both-tanks.star:22 (from both-tanks.star:48)`.
    pub fn place(&self) -> String {
        if self.via.is_empty() {
            self.at.clone()
        } else {
            format!("{} (from {})", self.at, self.via.join(", from "))
        }
    }
}

/// A start value or a parameter as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub name: String,
    pub variable: String,
    pub value: Val,
}

/// What `experiment(...)` said.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub at: String,
    pub plant: String,
    pub config: BTreeMap<String, serde_json::Value>,
    pub electrical: Electrical,
    pub start: Vec<Setting>,
    pub params: Vec<Setting>,
    pub dt: f64,
    pub pace: f64,
    pub record: Record,
    pub has_sequence: bool,
    /// The control file, relative to the experiment, as written.
    pub control: Option<String>,
}

/// What a run records.
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    /// Every slot.
    All,
    /// The signals and the simulation's own slots.
    Signals,
    /// These, and the simulation's own slots.
    Only(Vec<Target>),
}

/// Which list the steps being written go to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Part {
    Steps,
    Always,
}

#[derive(Debug, Default)]
pub(crate) struct State {
    pub settings: Option<Settings>,
    pub part: Option<Part>,
    pub steps: Vec<Written>,
    pub always: Vec<Written>,
}

/// What the evaluator keeps while an experiment runs.
#[derive(Debug, Default, ProvidesStaticType)]
pub(crate) struct Store {
    pub state: RefCell<State>,
}

fn store<'a>(eval: &'a Evaluator) -> anyhow::Result<&'a Store> {
    eval.extra
        .and_then(|e| e.downcast_ref::<Store>())
        .ok_or_else(|| anyhow!("the experiment evaluator's state is missing"))
}

/// `file:line` of a span.
pub(crate) fn line(span: &starlark::codemap::FileSpan) -> String {
    format!("{}:{}", span.filename(), span.resolve_span().begin.line + 1)
}

/// Where the native being called was called from, and the lines that
/// called the functions around it, innermost first.
pub(crate) fn place(eval: &Evaluator) -> (String, Vec<String>) {
    let at = eval
        .call_stack_top_location()
        .map(|s| line(&s))
        .unwrap_or_else(|| "<native>".into());
    let mut via: Vec<String> = eval
        .call_stack()
        .frames
        .iter()
        .filter_map(|f| f.location.as_ref().map(line))
        .collect();
    via.reverse();
    if via.first() == Some(&at) {
        via.remove(0);
    }
    (at, via)
}

fn push(eval: &Evaluator, kind: &str, step: Draft) -> anyhow::Result<NoneType> {
    let (at, via) = place(eval);
    let store = store(eval)?;
    let mut state = store.state.borrow_mut();
    let list = match state.part {
        Some(Part::Steps) => &mut state.steps,
        Some(Part::Always) => &mut state.always,
        None => bail!(
            "{kind} is a step of a sequence: call it inside the function given to experiment as `sequence` or `always`"
        ),
    };
    list.push(Written { step, at, via });
    Ok(NoneType)
}

/// A target as an argument: a tag, or a handle.
pub(crate) fn target(v: Value) -> anyhow::Result<Target> {
    if let Some(tag) = v.unpack_str() {
        return Ok(Target::Signal(tag.to_owned()));
    }
    if let Some(h) = v.downcast_ref::<Handle>() {
        return Ok(h.0.clone());
    }
    if let Some(t) = v.downcast_ref::<Thing>() {
        bail!("{t} is an instance, not one of its values: name the variable, as in {t}.level");
    }
    if let Some(l) = v.downcast_ref::<LoopRef>() {
        bail!(
            "{l} is a loop, not one of its values: name the slot, as in {l}.setpoint ({})",
            pf_ops::control::FIELDS.join(", ")
        );
    }
    bail!(
        "expected a signal's tag such as \"FV-101\", or truth(...).variable, or world(...).variable; got {} {v}",
        v.get_type()
    )
}

fn operand(v: Value) -> anyhow::Result<Operand> {
    if let Some(d) = v.downcast_ref::<Difference>() {
        return Ok(Operand::Difference(d.0.clone(), d.1.clone()));
    }
    target(v).map(Operand::One)
}

pub(crate) fn val(v: Value) -> anyhow::Result<Val> {
    if let Some(t) = v.unpack_str() {
        return Ok(Val::Text(t.to_owned()));
    }
    if let Some(b) = v.unpack_bool() {
        return Ok(Val::Bool(b));
    }
    if let Some(q) = v.downcast_ref::<Quantity>() {
        return Ok(Val::Quantity(q.value, q.unit));
    }
    match plain(v) {
        Some(n) if n.is_finite() => Ok(Val::Number(n)),
        _ => bail!(
            "expected a number, a bool or a quantity such as bar(3); got {} {v}",
            v.get_type()
        ),
    }
}

/// A duration in seconds: a time quantity, and nothing else.
pub(crate) fn seconds(v: Value, what: &str) -> anyhow::Result<f64> {
    if let Some(q) = v.downcast_ref::<Quantity>() {
        if let Some(("a time", k)) = dimension(q.unit) {
            ensure!(q.value >= 0.0, "{what} {q} is negative");
            return Ok(q.value * k);
        }
        bail!("{what} is a time, such as s(20); {q} is not");
    }
    bail!(
        "{what} is a time with its unit, such as s({v}); got {} {v}",
        v.get_type()
    )
}

fn compare<'v>(
    what: Value<'v>,
    how: Compare,
    a: Value<'v>,
    b: Option<Value<'v>>,
    eval: &mut Evaluator<'v, '_, '_>,
) -> anyhow::Result<Value<'v>> {
    let (at, _) = place(eval);
    let cond = Cond::Compare {
        what: operand(what)?,
        how,
        a: val(a)?,
        b: b.map(val).transpose()?,
        at,
    };
    Ok(eval.heap().alloc(Condition(cond)))
}

fn quantity<'v>(value: Value<'v>, unit: &'static str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
    match plain(value) {
        Some(v) if v.is_finite() => Ok(heap.alloc(Quantity { value: v, unit })),
        _ => bail!(
            "{unit} expects a finite number, got {} {value}",
            value.get_type()
        ),
    }
}

/// `{"TK-101": {"m_liq": kg(5)}}` as settings, in the order written.
fn settings(v: Option<Value>, what: &str) -> anyhow::Result<Vec<Setting>> {
    let Some(v) = v.filter(|v| !v.is_none()) else {
        return Ok(Vec::new());
    };
    let dict = DictRef::from_value(v).ok_or_else(|| {
        anyhow!("{what} is a dict of what the model has to its value: {{truth(\"TK-101\").m_liq: kg(5)}}")
    })?;
    let mut out = Vec::new();
    for (key, value) in dict.iter() {
        let (name, variable) = match key.downcast_ref::<Handle>().map(|h| &h.0) {
            Some(Target::Truth(name, variable)) => (name.clone(), variable.clone()),
            _ => bail!(
                "{what}: a key is what the model has, such as truth(\"TK-101\").m_liq; got {} {key}",
                key.get_type()
            ),
        };
        let value = val(value).map_err(|e| anyhow!("{what} {name}.{variable}: {e}"))?;
        out.push(Setting {
            name,
            variable,
            value,
        });
    }
    Ok(out)
}

fn json(v: Value) -> anyhow::Result<serde_json::Value> {
    if let Some(q) = v.downcast_ref::<Quantity>() {
        return Ok(serde_json::json!({"value": q.value, "unit": q.unit}));
    }
    if let Some(d) = DictRef::from_value(v) {
        let mut map = serde_json::Map::new();
        for (k, v) in d.iter() {
            let k = k
                .unpack_str()
                .ok_or_else(|| anyhow!("a config key is a name, got {k}"))?;
            map.insert(k.to_owned(), json(v)?);
        }
        return Ok(serde_json::Value::Object(map));
    }
    if let Some(l) = ListRef::from_value(v) {
        return l
            .iter()
            .map(json)
            .collect::<anyhow::Result<_>>()
            .map(serde_json::Value::Array);
    }
    v.to_json_value()
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Say what this experiment runs: which plant, how deep, from what state,
    /// and what it does. Call it once, at the top level.
    ///
    /// Everything here is checked before anything runs: an unknown tag or
    /// variable, a value in the wrong unit, a signal commanded that has no
    /// `set`, each is an error at the line that wrote it.
    ///
    /// # Arguments
    ///
    /// * `plant`: the plant's root sheet, relative to this file.
    /// * `config`: the plant's config values, as `--config` gives them.
    /// * `electrical`: `OFF` (fluidics only, the channels scaled straight
    ///   to the model), `IDEAL` (the wiring, every conductor an ideal join)
    ///   or `RESISTIVE` (every conductor its copper). `OFF` by default.
    /// * `start`: start values of what the model integrates, each keyed by
    ///   what it is: `{truth("TK-101").m_liq: kg(5)}`. A variable the model
    ///   computes from others, a tank's `level`, is refused: its start would
    ///   not hold.
    /// * `params`: parameter values the same way, `{truth("TK-101").V:
    ///   m3(0.07)}`, over what the design states.
    /// * `dt`: the step, a time; `s(0.02)` by default.
    /// * `pace`: the real-time factor of an attended run, 1 by default; 0 is
    ///   as fast as the model steps. A headless run always goes as fast.
    /// * `record`: `ALL` slots (the default), the `SIGNALS` only, or a list
    ///   of tags and handles.
    /// * `sequence`: a function of no arguments whose calls of `set`,
    ///   `wait`, `until`, `expect`, `hold` and `mark` are the steps, in
    ///   order.
    /// * `always`: a function the same way, whose steps are taken after the
    ///   sequence however it ended: where the plant is put back in a safe
    ///   state.
    /// * `control`: the plant's control loops, a `control.star` relative to
    ///   this file; its loops run beside the plant, and a sequence commands
    ///   them through `loop("name").setpoint` and `.enable`.
    ///
    /// Examples:
    ///
    /// ```python
    /// experiment(
    ///     plant = "../plant.star",
    ///     electrical = OFF,
    ///     start = {truth("TK-101").m_liq: kg(2)},
    ///     sequence = fill,
    ///     always = make_safe,
    /// )
    /// ```
    fn experiment<'v>(
        #[starlark(require = named)] plant: &str,
        #[starlark(require = named)] config: Option<Value<'v>>,
        #[starlark(require = named)] electrical: Option<Value<'v>>,
        #[starlark(require = named)] start: Option<Value<'v>>,
        #[starlark(require = named)] params: Option<Value<'v>>,
        #[starlark(require = named)] dt: Option<Value<'v>>,
        #[starlark(require = named)] pace: Option<Value<'v>>,
        #[starlark(require = named)] record: Option<Value<'v>>,
        #[starlark(require = named)] sequence: Option<Value<'v>>,
        #[starlark(require = named)] always: Option<Value<'v>>,
        #[starlark(require = named)] control: Option<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let (at, _) = place(eval);
        if let Some(before) = &store(eval)?.state.borrow().settings {
            bail!(
                "an experiment says what it runs once; experiment was already called at {}",
                before.at
            );
        }
        let config = match config.filter(|v| !v.is_none()) {
            None => BTreeMap::new(),
            Some(v) => {
                let d = DictRef::from_value(v)
                    .ok_or_else(|| anyhow!("config is a dict by name, as --config gives it"))?;
                let mut out = BTreeMap::new();
                for (k, v) in d.iter() {
                    let k = k
                        .unpack_str()
                        .ok_or_else(|| anyhow!("a config key is a name, got {k}"))?;
                    out.insert(k.to_owned(), json(v)?);
                }
                out
            }
        };
        let electrical = match electrical.filter(|v| !v.is_none()) {
            None => Electrical::Off,
            Some(v) => match v.downcast_ref::<Depth>() {
                Some(d) => d.0,
                None => bail!(
                    "electrical is OFF, IDEAL or RESISTIVE, the constants; got {} {v}",
                    v.get_type()
                ),
            },
        };
        let dt = match dt.filter(|v| !v.is_none()) {
            None => 0.02,
            Some(v) => seconds(v, "dt")?,
        };
        ensure!(dt > 0.0, "dt must be longer than nothing");
        let pace = match pace.filter(|v| !v.is_none()) {
            None => 1.0,
            Some(v) => match plain(v) {
                Some(p) if p.is_finite() && p >= 0.0 => p,
                _ => bail!(
                    "pace is a real-time factor, a number 0 or above; got {} {v}",
                    v.get_type()
                ),
            },
        };
        let record = match record.filter(|v| !v.is_none()) {
            None => Record::All,
            Some(v) => {
                if let Some(r) = v.downcast_ref::<Recorded>() {
                    if r.0 {
                        Record::All
                    } else {
                        Record::Signals
                    }
                } else if let Some(l) = ListRef::from_value(v) {
                    Record::Only(l.iter().map(target).collect::<anyhow::Result<_>>()?)
                } else {
                    bail!(
                        "record is ALL, SIGNALS or a list of tags and handles; got {} {v}",
                        v.get_type()
                    );
                }
            }
        };
        let function = |v: Option<Value<'v>>, what: &str| -> anyhow::Result<Value<'v>> {
            match v.filter(|v| !v.is_none()) {
                None => Ok(Value::new_none()),
                Some(f) if f.get_type() == "function" => Ok(f),
                Some(f) => bail!(
                    "{what} is a function of no arguments whose calls are the steps; got {} {f}",
                    f.get_type()
                ),
            }
        };
        let sequence = function(sequence, "sequence")?;
        let always = function(always, "always")?;
        let settings = Settings {
            at,
            plant: plant.to_owned(),
            config,
            electrical,
            start: settings(start, "start")?,
            params: settings(params, "params")?,
            dt,
            pace,
            record,
            has_sequence: !sequence.is_none(),
            control: control.map(str::to_owned),
        };
        eval.module()
            .set_extra_value(eval.heap().alloc((sequence, always)));
        store(eval)?.state.borrow_mut().settings = Some(settings);
        Ok(NoneType)
    }

    /// The electrical domain not simulated: each channel reaches the fluid
    /// model through its circuit's scaling.
    const OFF: Depth = Depth(Electrical::Off);
    /// The electrical domain as wired, every conductor an ideal join.
    const IDEAL: Depth = Depth(Electrical::Ideal);
    /// The electrical domain as wired, every conductor its copper
    /// resistance: what a long 2-wire lead does to a reading.
    const RESISTIVE: Depth = Depth(Electrical::Resistive);
    /// Record every slot on the bus.
    const ALL: Recorded = Recorded(true);
    /// Record the signals and the simulation's clock only.
    const SIGNALS: Recorded = Recorded(false);

    /// A signal by its tag, as a value: what a tag string means wherever a
    /// sequence takes one, and what `-` works on.
    ///
    /// # Arguments
    ///
    /// * `tag`: the signal's tag, `"PT-101"`.
    ///
    /// Examples:
    ///
    /// ```python
    /// expect(within(signal("TT-101") - truth("TT-101").T, K(0.2), K(3)))
    /// ```
    fn signal<'v>(tag: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(heap.alloc(Handle(Target::Signal(tag.to_owned()))))
    }

    /// What the model computes for an instance, which no sensor need
    /// report: its variables are its attributes, `truth("TK-101").level`.
    ///
    /// # Arguments
    ///
    /// * `name`: the instance's tag, its name (`"TK-101"`) or its path.
    ///
    /// Examples:
    ///
    /// ```python
    /// until(above(truth("TK-101").level, 0.6), timeout = s(90))
    /// ```
    fn truth<'v>(name: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(heap.alloc(Thing {
            world: false,
            name: name.to_owned(),
        }))
    }

    /// A control loop of the experiment's `control` file: its slots are its
    /// attributes. `setpoint` and `enable` are commanded; `working` (the
    /// rate-limited setpoint), `measure`, `error`, `output` and `state` are
    /// what the loop computes. A state is compared by its label:
    /// `equal(loop("boom").state, "on")`.
    ///
    /// A loop is a value with its slots as attributes, as `truth` and
    /// `world` are, and not a bare name: a bare string is a signal's tag, so
    /// a loop and a signal could never be told apart, and a bare loop would
    /// leave open whether its setpoint or its measurement is meant.
    ///
    /// # Arguments
    ///
    /// * `name`: the loop's name in the control file.
    ///
    /// Examples:
    ///
    /// ```python
    /// set(loop("boom").setpoint, mm(300))
    /// set(loop("boom").enable, True)
    /// until(within(loop("boom").error, mm(-1), mm(1)), timeout = s(10))
    /// ```
    fn r#loop<'v>(name: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(heap.alloc(LoopRef(name.to_owned())))
    }

    /// What is done to an instance by hand: its variables are its
    /// attributes, `world("S1").closed`, and a sequence can set them.
    ///
    /// # Arguments
    ///
    /// * `name`: the instance's tag, its name or its path.
    ///
    /// Examples:
    ///
    /// ```python
    /// set(world("S1").closed, True)
    /// ```
    fn world<'v>(name: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(heap.alloc(Thing {
            world: true,
            name: name.to_owned(),
        }))
    }

    /// Command a signal, or do something by hand.
    ///
    /// A tag commands the signal's `set`; a signal that only reads is
    /// refused. The value is in the signal's unit: a bool for a valve or a
    /// lamp, a quantity for a setpoint with a unit.
    ///
    /// # Arguments
    ///
    /// * `what`: a tag, or `world(...).variable`.
    /// * `value`: `True`, `False`, a number or a quantity.
    ///
    /// Examples:
    ///
    /// ```python
    /// set("FV-101", True)
    /// set(world("S1").closed, True)
    /// ```
    fn set<'v>(
        what: Value<'v>,
        value: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let step = Draft::Set {
            target: target(what)?,
            value: val(value)?,
        };
        push(eval, "set", step)
    }

    /// Wait a while of bus time.
    ///
    /// # Arguments
    ///
    /// * `duration`: a time, `s(20)`.
    ///
    /// Examples:
    ///
    /// ```python
    /// wait(s(5))
    /// ```
    fn wait<'v>(duration: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<NoneType> {
        let seconds = seconds(duration, "the wait")?;
        push(eval, "wait", Draft::Wait { seconds })
    }

    /// Wait until a condition holds, for at most `timeout`.
    ///
    /// A timeout fails the run and ends it, unless the wait is `optional`:
    /// then it is recorded and the run goes on.
    ///
    /// # Arguments
    ///
    /// * `condition`: what to wait for.
    /// * `timeout`: a time.
    /// * `optional`: whether running out of time is fine.
    ///
    /// Examples:
    ///
    /// ```python
    /// until(above(truth("TK-101").level, 0.6), timeout = s(90))
    /// ```
    fn until<'v>(
        condition: Value<'v>,
        #[starlark(require = named)] timeout: Value<'v>,
        #[starlark(require = named, default = false)] optional: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let step = Draft::Until {
            condition: self::condition(condition)?,
            timeout: seconds(timeout, "the timeout")?,
            optional,
        };
        push(eval, "until", step)
    }

    /// Expect a condition to hold now.
    ///
    /// A failed expectation fails the run, and ends it unless it is not
    /// `fatal`. Its name is what the result says; without one, the condition
    /// as written.
    ///
    /// # Arguments
    ///
    /// * `condition`: what should hold.
    /// * `name`: what the expectation is, in a few words.
    /// * `fatal`: whether a failure ends the run.
    ///
    /// Examples:
    ///
    /// ```python
    /// expect(below("PT-101", bar(1)), "the open vent holds the tank near ambient")
    /// ```
    fn expect<'v>(
        condition: Value<'v>,
        name: Option<&str>,
        #[starlark(require = named, default = true)] fatal: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let step = Draft::Expect {
            condition: self::condition(condition)?,
            name: name.map(str::to_owned),
            fatal,
        };
        push(eval, "expect", step)
    }

    /// Expect a condition to hold on every tick for a while.
    ///
    /// # Arguments
    ///
    /// * `condition`: what should hold.
    /// * `duration`: a time.
    /// * `name`: what the expectation is.
    /// * `fatal`: whether a failure ends the run.
    ///
    /// Examples:
    ///
    /// ```python
    /// hold(below("PT-101", bar(1)), s(20), "the vent keeps up with the fill")
    /// ```
    fn hold<'v>(
        condition: Value<'v>,
        duration: Value<'v>,
        name: Option<&str>,
        #[starlark(require = named, default = true)] fatal: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let step = Draft::Hold {
            condition: self::condition(condition)?,
            seconds: seconds(duration, "the hold")?,
            name: name.map(str::to_owned),
            fatal,
        };
        push(eval, "hold", step)
    }

    /// Put a line of text in the record.
    ///
    /// # Arguments
    ///
    /// * `text`: what to say.
    ///
    /// Examples:
    ///
    /// ```python
    /// mark("vent down")
    /// ```
    fn mark<'v>(text: &str, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<NoneType> {
        push(
            eval,
            "mark",
            Draft::Mark {
                text: text.to_owned(),
            },
        )
    }

    /// The value is greater than `level`.
    ///
    /// # Arguments
    ///
    /// * `what`: a tag (the signal as read), a handle, or a difference of
    ///   two.
    /// * `level`: in `what`'s unit.
    ///
    /// Examples:
    ///
    /// ```python
    /// above("PT-101", bar(2))
    /// ```
    fn above<'v>(
        what: Value<'v>,
        level: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        compare(what, Compare::Above, level, None, eval)
    }

    /// The value is less than `level`.
    ///
    /// # Arguments
    ///
    /// * `what`: a tag, a handle, or a difference of two.
    /// * `level`: in `what`'s unit.
    ///
    /// Examples:
    ///
    /// ```python
    /// below(truth("TK-101").level, 0.01)
    /// ```
    fn below<'v>(
        what: Value<'v>,
        level: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        compare(what, Compare::Below, level, None, eval)
    }

    /// The value is from `low` to `high`, both included.
    ///
    /// # Arguments
    ///
    /// * `what`: a tag, a handle, or a difference of two.
    /// * `low`, `high`: in `what`'s unit.
    ///
    /// Examples:
    ///
    /// ```python
    /// within(signal("TT-101") - truth("TT-101").T, K(0.2), K(3))
    /// ```
    fn within<'v>(
        what: Value<'v>,
        low: Value<'v>,
        high: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        compare(what, Compare::Within, low, Some(high), eval)
    }

    /// The value is `value`, within `tolerance`.
    ///
    /// # Arguments
    ///
    /// * `what`: a tag, a handle, or a difference of two.
    /// * `value`: in `what`'s unit; `True` or `False` for a valve or a
    ///   switch.
    /// * `tolerance`: in `what`'s unit; none by default.
    ///
    /// Examples:
    ///
    /// ```python
    /// equal("FV-101", True)
    /// ```
    fn equal<'v>(
        what: Value<'v>,
        value: Value<'v>,
        tolerance: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let tolerance = tolerance.unwrap_or_else(|| eval.heap().alloc(0));
        compare(what, Compare::Equal, value, Some(tolerance), eval)
    }
}

/// The units a value is written in, for an experiment and a control file
/// alike.
#[starlark_module]
pub(crate) fn units(builder: &mut GlobalsBuilder) {
    /// A time in seconds.
    ///
    /// # Arguments
    ///
    /// * `value`: the number of seconds.
    ///
    /// Examples:
    ///
    /// ```python
    /// wait(s(20))
    /// ```
    fn s<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "s", heap)
    }
    /// A time in milliseconds, a quantity like `s`.
    fn ms<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "ms", heap)
    }
    /// A pressure in bar. A signal reads as its transmitter does, gauge;
    /// the model's own pressures are absolute pascal.
    fn bar<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "bar", heap)
    }
    /// A pressure in pascal.
    fn Pa<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "Pa", heap)
    }
    /// A temperature, or a difference of two, in kelvin.
    fn K<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "K", heap)
    }
    /// A mass in kilograms.
    fn kg<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "kg", heap)
    }
    /// A current in amperes.
    fn A<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "A", heap)
    }
    /// A current in milliamperes.
    fn mA<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mA", heap)
    }
    /// A resistance in ohm.
    fn ohm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "ohm", heap)
    }
    /// A voltage in volts.
    fn V<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "V", heap)
    }
    /// A power in watts.
    fn W<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "W", heap)
    }
    /// A volume in cubic metres.
    fn m3<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "m3", heap)
    }
    /// A length in metres.
    fn m<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "m", heap)
    }
    /// A length in millimetres: a cylinder's stroke, a position.
    fn mm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mm", heap)
    }
    /// An angle in radians.
    fn rad<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "rad", heap)
    }
    /// An angle in degrees.
    fn deg<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "deg", heap)
    }
    /// A fraction in percent: a duty, `percent(30)` is 0.3 of the time.
    fn percent<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "%", heap)
    }
    /// A speed of rotation in revolutions per minute: a motor's.
    fn rpm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "rpm", heap)
    }
    /// A frequency in hertz: a drive's output.
    fn Hz<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "Hz", heap)
    }
    /// A volume flow in litres per minute: a pump's delivery.
    fn lpm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "l/min", heap)
    }
    /// A force in newtons: a cylinder's.
    fn N<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "N", heap)
    }
    /// A force in kilonewtons.
    fn kN<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "kN", heap)
    }
    /// A torque in newton metres.
    fn Nm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "N.m", heap)
    }
    /// A power in kilowatts.
    fn kW<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "kW", heap)
    }
}
