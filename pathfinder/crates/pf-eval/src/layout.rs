//! A sheet is two files: what it is, and how it is built.
//!
//! # The schematic and the layout sheet
//!
//! `cabinet.star` is the schematic: it makes every part that has a port and
//! every net, and puts the ports on the nets. The netlist is complete
//! without anything else. `cabinet.layout.star`, beside it, is its layout
//! sheet: it says how that schematic is built, and connects nothing.
//!
//! The layout sheet is evaluated in the schematic's scope, as the files of
//! one Go package share theirs: every name the schematic binds at its top
//! level is in scope, with no import and no prefix. The names are read
//! only: the schematic's values are frozen before the layout sheet starts,
//! and a layout sheet that binds a name the schematic binds is refused at
//! that line. What a schematic loads is its own, as an import is a file's
//! own in Go; a layout sheet loads what it uses itself.
//!
//! It is evaluated once for every instance of its schematic, right after
//! that instance's schematic and before the instance closes, so what it
//! states is the instance's as if the schematic had stated it, and an
//! error points at the layout sheet's line.
//!
//! # What a layout sheet can call
//!
//! The same language, and other calls, as a `BUILD` file and a `.bzl` file
//! are in Bazel. A layout sheet sees every name a schematic does, and the
//! calls that would make a net or put a port on one refuse there with an
//! error that names the schematic: a net (`Net()`, a net type), `io`,
//! `config`, `Module`, an interface or an instance of one, and a part with
//! ports. Nor is what a reader is shown of the schematic stated there:
//! `Presentation`, `Function` and `Channel` refuse too. What is left is how
//! the schematic is built: conductors, cables and pipes between its ports,
//! the terminations on their ends, parts without ports, the panel and the
//! enclosure, the policies, the kind call, `expose` and `land`. A refusal names
//! the call rather than leaving it undefined, so the message can say where
//! it belongs.
//!
//! # What an assembly exposes
//!
//! `expose(...)` is the layout twin of `io`: the parts, ports and free
//! conductor ends of this assembly that the outside may land on or mate
//! with. What each exposes is a set of ports on the assembly's io nets:
//!
//! - a part, `x0_l`: its ports that are on an io net, and no other;
//! - a module inside, `m1`: the ports it reaches on an io net, every part's
//!   of a plain module, what its own layout sheet exposes of an assembly;
//! - a group of ports, `x10.face`: those of the group on an io net;
//! - a port, `x1.p1`, or a parameter over ports, `x1.p`: those, each of
//!   which has to be on an io net;
//! - a conductor, `w1`, or a cable: its free end, or each conductor's;
//! - several parts as one group, as `Strip(...)` returns its own,
//!   `expose(Strip(t1, t2, t3))`: the ports they have on an io net, a
//!   spare among them or not.
//!
//! Every io net that reaches a port inside needs something exposed on it,
//! and each item exposed has to expose something: a part, module or group
//! with nothing on an io net is an error at its line, as is a port on no
//! io net or a conductor with no free end. A conductor from outside that arrives through an io field
//! lands on the first port exposed on its net, which replaces, for a
//! module with a layout sheet, the rule that it lands on the first port
//! its schematic passed the field into.
//!
//! A conductor's free end exposed on an io net is a lead: it leaves the
//! assembly at that field, finished where it is built, `FERRULE_05(w1.b1)`.
//! Where it lands is said in the layout sheet above, `land(h.w1.b1,
//! jb.x2.a)`, since the assembly it leaves and the one it lands in are
//! siblings and neither sees the other; a lead nobody lands lands where its
//! net is reached outside.
//!
//! # A module in the layout sheet above it
//!
//! A module declaring an assembly kind or exposing its interface is a product. A
//! layout sheet above it sees it as one component: it places it whole, and
//! reads off it only what it exposes, `cab.x0_l`, with only its exposed
//! ports; anything else, `cab.k1`, is a value that is the error naming what
//! the assembly exposes, wherever it is used. A module with neither
//! declaration is transparent: `m1.q1` is a part the layout sheet above places
//! and wires as its own, a wire between two of the module's own parts too,
//! `Wire("W21", m1.q1.t1, m1.k1.l1)`: the sheet that states it names it,
//! and it is built in the module its net is. A schematic still reads
//! nothing off a child.
//!
//! A conductor names the ports its ends land on, which the schematic put on
//! one net, and nothing it can be given puts a port on a net
//! ([`crate::build`], "What a layout sheet states"). What a layout sheet
//! does not state, the wiring policy derives, and what it states wins: a
//! stated conductor joins the groups of its ends, and the policy wires the
//! rest of its net.
//!
//! A layout sheet with no schematic beside it is an error at that file,
//! and so is a layout sheet built, made a module or loaded as a sheet.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use allocative::Allocative;
use anyhow::{anyhow, bail};
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module, starlark_simple_value,
    syntax::{
        ast::{AssignTargetP, AstAssignTarget, AstStmt, Stmt},
        AstModule,
    },
    values::{
        list::ListRef, none::NoneType, starlark_value, tuple::TupleRef, Heap, NoSerialize,
        ProvidesStaticType, StarlarkPagablePanic, StarlarkValue, Value, ValueLike,
    },
};

use crate::{
    build::Exposed,
    globals,
    values::{
        CableValue, ComponentValue, ConductorValue, EndValue, ParameterValue, PortGroupValue,
        PortValue,
    },
    EvalError,
};

/// What a layout sheet's name ends in: `cabinet.layout.star` lies beside
/// `cabinet.star`.
pub const SUFFIX: &str = ".layout.star";

/// Whether `path` names a layout sheet.
pub fn is_layout_sheet(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(SUFFIX))
}

/// The layout sheet of the schematic `sheet`, whether or not it exists:
/// `cabinet.star` has `cabinet.layout.star`.
pub fn layout_sheet_of(sheet: &Path) -> Option<PathBuf> {
    let name = sheet.file_name()?.to_string_lossy();
    let stem = name.strip_suffix(".star")?;
    Some(sheet.with_file_name(format!("{stem}{SUFFIX}")))
}

/// The schematic a layout sheet states how is built: `cabinet.layout.star`
/// is `cabinet.star`'s.
pub fn schematic_of(layout: &Path) -> Option<PathBuf> {
    let name = layout.file_name()?.to_string_lossy();
    let stem = name.strip_suffix(SUFFIX)?;
    Some(layout.with_file_name(format!("{stem}.star")))
}

thread_local! {
    /// The layout sheet being evaluated on this thread, if one is: the one
    /// place a build keeps it. It is a thread-local rather than a field of
    /// the evaluation because one reader has no evaluator to find that
    /// through: starlark asks a value for an attribute, `cab.x0_l`, with
    /// the attribute and a heap only, and a module's attributes are what
    /// a layout sheet reads and a schematic does not. Every other reader
    /// asks here too, so the answer is one.
    static READING: std::cell::RefCell<Option<Reading>> = const { std::cell::RefCell::new(None) };
}

/// The layout sheet being evaluated, if one is.
pub(crate) fn reading() -> Option<Reading> {
    READING.with(|reading| reading.borrow().clone())
}

/// While it lives, `reading` is what is being evaluated: a layout sheet,
/// or, with none, a file loaded for its definitions, which is neither
/// sheet's.
pub(crate) struct Guard(Option<Reading>);
impl Guard {
    pub fn enter(reading: Option<Reading>) -> Self {
        Self(READING.with(|current| current.replace(reading)))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        let previous = self.0.take();
        READING.with(|current| *current.borrow_mut() = previous);
    }
}

/// What a layout sheet reads off an assembly that the assembly does not
/// expose: a value that is the error saying so, wherever it is used, since
/// reading an attribute cannot fail with a message of its own.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct Hidden {
    pub message: String,
}
starlark_simple_value!(Hidden);

impl std::fmt::Display for Hidden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[starlark_value(type = "hidden")]
impl<'v> StarlarkValue<'v> for Hidden {
    // Whatever is read off it is not reached either.
    fn get_attr(&self, _attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        Some(heap.alloc(self.clone()))
    }
}

/// A part of an assembly that its layout sheet exposes, as a layout sheet
/// above reaches it: its exposed ports, to land on, and nothing else. It
/// is not placed there: an assembly is placed whole.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ExposedPart {
    /// The part with only its exposed ports, and the parameters over them.
    pub part: ComponentValue,
    /// The assembly's name, as messages give it.
    pub assembly: String,
}
starlark_simple_value!(ExposedPart);

impl ExposedPart {
    fn name(&self) -> &str {
        self.part.path.rsplit('/').next().unwrap_or(&self.part.path)
    }

    /// What it exposes, by the names a sheet reads them by.
    fn exposes(&self) -> Vec<String> {
        let mut names = self.part.parameters.keys().cloned().collect::<Vec<_>>();
        // A pin a parameter already names is shown by that name.
        let named: Vec<&String> = self.part.parameters.values().flatten().collect();
        names.extend(
            (self.part.pins.keys())
                .filter(|pin| !named.contains(pin))
                .cloned(),
        );
        names
    }

    fn hidden(&self, attribute: &str) -> Hidden {
        Hidden {
            message: format!(
                "{attribute} of {self} is not reached: {} exposes {}'s {} only",
                self.assembly,
                self.name(),
                self.exposes().join(", ")
            ),
        }
    }
}

/// `X1 of CAB-1`.
impl std::fmt::Display for ExposedPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {}", self.name(), self.assembly)
    }
}

#[starlark_value(type = "exposed_part")]
impl<'v> StarlarkValue<'v> for ExposedPart {
    /// An exposed port, or the error naming what is exposed.
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        Some(
            self.part
                .get_attr(attribute, heap)
                .unwrap_or_else(|| heap.alloc(self.hidden(attribute))),
        )
    }

    fn dir_attr(&self) -> Vec<String> {
        self.exposes()
    }

    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let pin = index.unpack_str().unwrap_or_default();
        self.part
            .get_attr(pin, heap)
            .ok_or_else(|| starlark::Error::new_other(anyhow!("{}", self.hidden(pin))))
    }
}

/// A module inside an assembly that its layout sheet exposes, as a layout
/// sheet above reaches it: the parts of it that are exposed, to land on,
/// and nothing else. It is not placed there: the assembly is placed whole.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ExposedModule {
    /// The module with only its exposed parts.
    pub module: crate::modules::ModuleValue,
    /// The assembly's name, as messages give it.
    pub assembly: String,
}
starlark_simple_value!(ExposedModule);

impl ExposedModule {
    fn name(&self) -> &str {
        self.module
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&self.module.path)
    }
}

/// `X2 of JB-1`.
impl std::fmt::Display for ExposedModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {}", self.name(), self.assembly)
    }
}

#[starlark_value(type = "exposed_part")]
impl<'v> StarlarkValue<'v> for ExposedModule {
    /// An exposed part of it, or the error naming what is exposed.
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        if let Some(part) = self.module.parts.get(attribute) {
            return Some(part.alloc(heap));
        }
        let exposes: Vec<&str> = self.module.parts.keys().map(String::as_str).collect();
        Some(heap.alloc(Hidden {
            message: format!(
                "{attribute} of {self} is not reached: {} exposes {}'s {} only",
                self.assembly,
                self.name(),
                exposes.join(", ")
            ),
        }))
    }

    fn dir_attr(&self) -> Vec<String> {
        self.module.parts.keys().cloned().collect()
    }
}

/// The ports of everything a module reaches: its parts', its exposed
/// parts', and its modules', all the way down.
fn ports_within(module: &crate::modules::ModuleValue) -> Vec<String> {
    use crate::modules::Reached;
    let mut out = vec![];
    for part in module.parts.values() {
        match part {
            Reached::Component(part) => out.extend(part.pins.values().map(|p| p.id.clone())),
            Reached::Exposed(part) => out.extend(part.part.pins.values().map(|p| p.id.clone())),
            Reached::Module(inner) => out.extend(ports_within(inner)),
            Reached::ExposedModule(inner) => out.extend(ports_within(&inner.module)),
            Reached::Dict(parts) => out.extend(ports_within(&crate::modules::ModuleValue {
                parts: parts.clone(),
                ..module.clone()
            })),
            Reached::List(parts) => out.extend(ports_within(&crate::modules::ModuleValue {
                parts: (parts.iter().enumerate())
                    .map(|(k, part)| (k.to_string(), part.clone()))
                    .collect(),
                ..module.clone()
            })),
            Reached::Cable(_) | Reached::Conductor(_) => {}
        }
    }
    out
}

/// The error `value` is, when it is what an assembly does not expose.
pub(crate) fn unreached(value: Value) -> anyhow::Result<()> {
    match value.downcast_ref::<Hidden>() {
        Some(hidden) => bail!("{}", hidden.message),
        None => Ok(()),
    }
}

/// A layout sheet being evaluated: the schematic it reads, as messages
/// name it.
#[derive(Debug, Clone)]
pub(crate) struct Reading {
    pub schematic: String,
}

/// Every layout sheet in `dir` whose schematic is not there, as an error at
/// the first: a layout sheet states how its schematic is built, and with
/// none it states nothing.
pub(crate) fn orphans(dir: &Path) -> Result<(), EvalError> {
    let Ok(entries) = crate::cache::list(dir) else {
        return Ok(());
    };
    let mut found: Vec<PathBuf> = entries
        .into_iter()
        .filter(|path| is_layout_sheet(path))
        .filter(|path| {
            schematic_of(path).is_some_and(|schematic| !crate::cache::is_file(&schematic))
        })
        .collect();
    found.sort();
    match found.first() {
        None => Ok(()),
        Some(layout) => {
            let name = |p: &Path| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            };
            let schematic = schematic_of(layout).expect("found by its suffix");
            Err(EvalError::new(
                format!("{}:1:1", layout.display()),
                format!(
                    "{} is the layout sheet of {}, and there is no {}: a layout sheet states how its schematic is built",
                    name(layout),
                    name(&schematic),
                    name(&schematic)
                ),
            ))
        }
    }
}

/// The error for building, instantiating or loading a layout sheet as if it
/// were a sheet of its own.
pub(crate) fn not_a_sheet(layout: &Path) -> String {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    match schematic_of(layout) {
        Some(schematic) => format!(
            "{} is a layout sheet: it is evaluated with its schematic, {}; name that instead",
            name(layout),
            name(&schematic)
        ),
        None => format!("{} is a layout sheet", name(layout)),
    }
}

/// The names a sheet binds at its top level, each with the place that
/// binds it first: assignments, `def`s and `for` targets, and with `loads`,
/// the names its `load()`s bind too.
pub(crate) fn bindings(ast: &AstModule, loads: bool) -> BTreeMap<String, String> {
    fn target(lhs: &AstAssignTarget, ast: &AstModule, out: &mut BTreeMap<String, String>) {
        match &lhs.node {
            AssignTargetP::Identifier(name) => {
                out.entry(name.node.ident.clone())
                    .or_insert_with(|| ast.file_span(name.span).to_string());
            }
            AssignTargetP::Tuple(items) => {
                for item in items {
                    target(item, ast, out);
                }
            }
            AssignTargetP::Index(_) | AssignTargetP::Dot(..) => {}
        }
    }
    fn visit(stmt: &AstStmt, ast: &AstModule, loads: bool, out: &mut BTreeMap<String, String>) {
        match &stmt.node {
            Stmt::Statements(stmts) => {
                for stmt in stmts {
                    visit(stmt, ast, loads, out);
                }
            }
            Stmt::Assign(assign) => target(&assign.lhs, ast, out),
            Stmt::AssignModify(lhs, ..) => target(lhs, ast, out),
            Stmt::Def(def) => {
                out.entry(def.name.node.ident.clone())
                    .or_insert_with(|| ast.file_span(def.name.span).to_string());
            }
            Stmt::For(each) => {
                target(&each.var, ast, out);
                visit(&each.body, ast, loads, out);
            }
            Stmt::If(_, body) => visit(body, ast, loads, out),
            Stmt::IfElse(_, branches) => {
                visit(&branches.0, ast, loads, out);
                visit(&branches.1, ast, loads, out);
            }
            Stmt::Load(load) if loads => {
                for arg in &load.args {
                    out.entry(arg.local.node.ident.clone())
                        .or_insert_with(|| ast.file_span(arg.local.span).to_string());
                }
            }
            _ => {}
        }
    }
    let mut out = BTreeMap::new();
    visit(ast.statement(), ast, loads, &mut out);
    out
}

/// Refuse a layout sheet that binds a name its schematic binds: the
/// schematic's names are read there, never replaced.
pub(crate) fn rebinds(
    layout: &AstModule,
    schematic: &BTreeMap<String, String>,
    schematic_name: &str,
) -> Result<(), EvalError> {
    let bound = bindings(layout, true);
    let mut clashes: Vec<(&String, &String)> = (bound.iter())
        .filter(|(name, _)| schematic.contains_key(*name))
        .collect();
    clashes.sort_by(|a, b| a.1.cmp(b.1));
    if let Some((name, at)) = clashes.first() {
        return Err(EvalError::new(
            at.as_str(),
            format!(
                "{name} is {schematic_name}'s (bound at {}): a layout sheet reads its schematic's names and binds none of them",
                schematic[*name]
            ),
        ));
    }
    Ok(())
}

/// What one value given to `expose` exposes.
fn exposed(value: Value) -> anyhow::Result<Exposed> {
    unreached(value)?;
    if let Some(part) = value.downcast_ref::<ComponentValue>() {
        return Ok(Exposed::Part(part.path.clone()));
    }
    // A part a child assembly exposes is exposed again by its ports.
    if let Some(part) = value.downcast_ref::<ExposedPart>() {
        return Ok(Exposed::Ports(
            part.part.pins.values().map(|p| p.id.clone()).collect(),
        ));
    }
    if let Some(port) = value.downcast_ref::<PortValue>() {
        return Ok(Exposed::Ports(vec![port.id.clone()]));
    }
    if let Some(parameter) = value.downcast_ref::<ParameterValue>() {
        return Ok(Exposed::Ports(
            parameter.ports.iter().map(|p| p.id.clone()).collect(),
        ));
    }
    if let Some(conductor) = value.downcast_ref::<ConductorValue>() {
        return Ok(Exposed::Conductor(conductor.id.clone()));
    }
    if let Some(end) = value.downcast_ref::<EndValue>() {
        return Ok(Exposed::Conductor(end.id.clone()));
    }
    // A port group exposes those of its ports on the io nets, `x10.face`,
    // as a part does.
    if let Some(group) = value.downcast_ref::<PortGroupValue>() {
        return Ok(Exposed::Within(
            format!("{}:{}", group.component, group.prefix),
            group.ports.values().map(|p| p.id.clone()).collect(),
        ));
    }
    // A module exposes what it reaches that is on the io nets: a plain
    // module all of its parts, a child assembly what it exposes.
    if let Some(module) = value.downcast_ref::<crate::modules::ModuleValue>() {
        return Ok(Exposed::Within(module.path.clone(), ports_within(module)));
    }
    if let Some(module) = value.downcast_ref::<ExposedModule>() {
        return Ok(Exposed::Within(
            module.module.path.clone(),
            ports_within(&module.module),
        ));
    }
    if let Some(cable) = value.downcast_ref::<CableValue>() {
        return Ok(Exposed::Cable(
            cable.path.clone(),
            (cable.conductors.iter())
                .map(|(_, [a, _])| a.id.clone())
                .collect(),
        ));
    }
    // Several parts as one group, as `Strip(...)` returns its own: the
    // ports they reach on the io nets, a part with none among them or not.
    let several = ListRef::from_value(value)
        .map(ListRef::content)
        .or_else(|| TupleRef::from_value(value).map(TupleRef::content));
    if let Some(parts) = several {
        let mut ports = vec![];
        for part in parts {
            unreached(*part)?;
            if let Some(part) = part.downcast_ref::<ComponentValue>() {
                ports.extend(part.pins.values().map(|p| p.id.clone()));
            } else if let Some(part) = part.downcast_ref::<ExposedPart>() {
                ports.extend(part.part.pins.values().map(|p| p.id.clone()));
            } else if let Some(module) = part.downcast_ref::<crate::modules::ModuleValue>() {
                ports.extend(ports_within(module));
            } else if let Some(module) = part.downcast_ref::<ExposedModule>() {
                ports.extend(ports_within(&module.module));
            } else {
                bail!(
                    "a list given to expose is parts and modules read as one group, Strip(...); got {} in it",
                    part.get_type()
                )
            }
        }
        return Ok(Exposed::Parts(ports));
    }
    bail!(
        "expose takes the parts, ports and conductors with a free end that the outside lands on or mates with; got {}",
        value.get_type()
    )
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Land a lead of an assembly below this one on a port: stated in the
    /// layout sheet above both, since the assembly the lead leaves and the
    /// one it lands in are siblings, and neither sees the other.
    ///
    /// The lead is a conductor's free end its own assembly exposes; it
    /// leaves that assembly on an io net, and the port has to be on the
    /// same net, outside it: a layout sheet connects nothing. A lead no
    /// sheet lands lands where its net is reached outside, as a wiring
    /// policy finds it.
    ///
    /// # Arguments
    ///
    /// * `lead`: a lead's end, `harness.w1.b1`, or a conductor whose one
    ///   end is a lead.
    /// * `on`: a port, or a parameter over ports one net goes on: the first
    ///   of them no lead lands on yet.
    ///
    /// Examples:
    ///
    /// ```python
    /// land(w_field.w1.b1, jb.x2.t1.a)
    /// ```
    fn land<'v>(
        #[starlark(require = pos)] lead: Value<'v>,
        #[starlark(require = pos)] on: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        store.layout_only(|layout| {
            format!("land is stated in a layout sheet, {layout}: where a lead lands is how the assemblies are built")
        })?;
        unreached(lead)?;
        let (id, which) = if let Some(end) = lead.downcast_ref::<EndValue>() {
            (end.id.clone(), Some(end.end))
        } else if let Some(conductor) = lead.downcast_ref::<ConductorValue>() {
            (conductor.id.clone(), None)
        } else {
            bail!(
                "land takes a lead, a conductor's end an assembly below exposes, w1.b1; got {}",
                lead.get_type()
            )
        };
        let ports = globals::ports_of(on)?
            .ok_or_else(|| anyhow!("a lead lands on a port, x1.p1; got {}", on.get_type()))?;
        let mut state = store.state.borrow_mut();
        state.build.land_lead(&id, which, &ports)?;
        Ok(NoneType)
    }

    /// Say what of this assembly the outside may land on or mate with: the
    /// layout twin of `io`, stated in a layout sheet.
    ///
    /// A part exposes its ports on the module's io nets, and no other. A
    /// module inside exposes the ports it reaches on them: every part's of
    /// a plain module, what its own layout sheet exposes of an assembly. A
    /// group of ports, `x10.face`, exposes those of it on an io net. A port,
    /// or a parameter over ports, exposes itself, and has to be on an io
    /// net. A conductor or a cable exposes its free ends, as leads: a field
    /// cable that leaves the cabinet says so once, `expose(w)`, with its
    /// length, and its far ends are the outside's to land and finish, so
    /// nothing is said of them here; the cable's own side, its gland, the
    /// ports it lands on and its part, is checked as any other, whether
    /// its nets are io or not. A sheet above lands a lead with `land(...)`
    /// only where it leaves on an io net: the net is passed through the io,
    /// and landing one on a net no io is, is an error at that line. A list of
    /// parts is one group, as `Strip(...)` returns its own: the ports they
    /// have on an io net, whether each part has one or not. A part,
    /// module or group with nothing on an io net exposes nothing, and is an
    /// error at its line; so is a conductor with no free end. Every io net
    /// that reaches a port inside needs something exposed on it. A conductor from
    /// outside that arrives through an io field lands on the first port
    /// exposed on its net, and the wiring policy wires onward from there.
    /// A layout sheet above an assembly reaches only what it exposes.
    ///
    /// # Arguments
    ///
    /// * `items`: parts, modules, groups of ports, ports, parameters over
    ///   ports, conductors and cables with a free end, or lists of parts, of
    ///   this module.
    ///
    /// Examples:
    ///
    /// ```python
    /// expose(x0_l, x0_n, x0_pe, x2_1.p1, x10.face, w1)
    /// expose(Strip(t1, t2, t3))
    /// ```
    fn expose<'v>(
        #[starlark(args)] items: starlark::values::tuple::UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        store.layout_only(|layout| {
            format!("expose is stated in a layout sheet, {layout}: what of an assembly the outside reaches is how it is built")
        })?;
        let at = globals::sheet_line(eval);
        if store
            .state
            .borrow()
            .build
            .current()
            .aspects
            .contains_key("pf.location")
        {
            bail!("a location groups parts; expose the product interface on its own layout sheet");
        }
        let items = (items.items.into_iter())
            .map(exposed)
            .collect::<anyhow::Result<Vec<_>>>()?;
        if items.is_empty() {
            return Err(anyhow!("expose takes at least one part, port or conductor"));
        }
        let mut contexts = store.contexts.borrow_mut();
        let context = contexts.last_mut().expect("an instance is open");
        context
            .exposed
            .extend(items.into_iter().map(|item| (item, at.clone())));
        Ok(NoneType)
    }
}
