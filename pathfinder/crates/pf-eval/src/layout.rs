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
//! enclosure, the policies, the kind call, `bind` and `land`. A refusal names
//! the call rather than leaving it undefined, so the message can say where
//! it belongs.
//!
//! # Product interfaces
//!
//! A product layout binds each io that reaches hardware to its exact
//! port or flying lead. The parent places the product whole and reaches
//! only these bindings by io name. A transparent function instead lets a
//! layout above place its parts. A Location groups parts and has no io.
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
        dict::DictRef, list::ListRef, none::NoneType, starlark_value, Heap, NoSerialize,
        ProvidesStaticType, StarlarkPagablePanic, StarlarkValue, Value, ValueLike,
    },
};

use crate::{
    build::Build,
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
    fn at(&self, _key: Value<'v>, _heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        Err(starlark::Error::new_other(anyhow!("{}", self.message)))
    }
    // Whatever is read off it is not reached either.
    fn get_attr(&self, _attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        Some(heap.alloc(self.clone()))
    }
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

#[derive(Debug, Clone)]
pub(crate) enum Exit {
    Port(PortValue),
    Lead(EndValue),
}

/// A product publishes a tree with the same shape as its declared io.
/// Leaves are ordinary port and conductor-end handles. No internal part
/// is reachable through this value.
#[derive(
    Debug, Clone, Default, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct Bound {
    #[allocative(skip)]
    ends: BTreeMap<String, Exit>,
}
starlark_simple_value!(Bound);

impl Bound {
    pub fn alloc<'v>(&self, heap: Heap<'v>) -> Value<'v> {
        match self.ends.get("") {
            Some(Exit::Port(pin)) => heap.alloc(pin.clone()),
            Some(Exit::Lead(end)) => heap.alloc(end.clone()),
            None => heap.alloc(self.clone()),
        }
    }

    fn child(&self, prefix: &str) -> Option<Bound> {
        let ends: BTreeMap<_, _> = self
            .ends
            .iter()
            .filter_map(|(name, end)| {
                let suffix = name.strip_prefix(prefix)?;
                (suffix.is_empty() || suffix.starts_with(['.', '[']))
                    .then(|| (suffix.to_owned(), end.clone()))
            })
            .collect();
        (!ends.is_empty()).then_some(Bound { ends })
    }
}

impl std::fmt::Display for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "bound io {:?}", self.ends.keys())
    }
}

#[starlark_value(type = "bound_io")]
impl<'v> StarlarkValue<'v> for Bound {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        Some(self.child(&format!(".{attribute}"))?.alloc(heap))
    }
    fn at(&self, key: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let prefix = key
            .unpack_str()
            .map_or_else(|| format!("[{key}]"), |s| format!(".{s}"));
        self.child(&prefix)
            .map(|child| child.alloc(heap))
            .ok_or_else(|| starlark::Error::new_other(anyhow!("no bound field {key} in {self}")))
    }
}

#[derive(Default)]
pub(crate) struct Bindings {
    /// Each flattened io field maps to its declared name and source span.
    pub sites: BTreeMap<String, (String, String)>,
    pub ends: BTreeMap<String, Exit>,
}

impl Bindings {
    pub fn finish(
        self,
        build: &mut Build,
    ) -> Result<BTreeMap<String, crate::modules::Reached>, EvalError> {
        let here = build.current().path.clone();
        let mut entries = serde_json::Map::new();
        let mut public = BTreeMap::new();
        for (field, net) in &build.current().io {
            let (name, site) = &self.sites[field];
            let Some(exit) = self.ends.get(field) else {
                if let Some(port) = build
                    .design
                    .ports
                    .iter()
                    .find(|p| p.net == *net && pf_ir::within(&p.instance, &here))
                {
                    return Err(EvalError::new(site,format!("io {field} reaches {} in {here} but has no binding. Use bind({name}, ...) in its layout sheet", port.id)));
                }
                continue;
            };
            if let Exit::Port(port) = exit {
                entries.insert(field.clone(), port.id.clone().into());
            }
            public
                .entry(name.to_owned())
                .or_insert_with(Bound::default)
                .ends
                .insert(field[name.len()..].to_owned(), exit.clone());
        }
        build.products.insert(here);
        // Where no kind was declared, retain the explicit product
        // boundary for readers. A mere layout file can also be transparent.
        if !build.current().aspects.contains_key("assembly") {
            build
                .current_mut()
                .aspects
                .insert("pf.product".into(), true.into());
        }
        if !entries.is_empty() {
            build
                .current_mut()
                .aspects
                .insert(pf_aspects::ENTRIES.into(), entries.into());
        }
        Ok(public
            .into_iter()
            .map(|(name, group)| (name, crate::modules::Reached::Interface(group)))
            .collect())
    }

    fn bind(
        &mut self,
        build: &mut Build,
        io: &crate::interfaces::IoValue,
        target: Value,
    ) -> anyhow::Result<()> {
        let mut fields = vec![];
        io.fields("", &mut fields);
        let mut exits = vec![];
        candidates(build, target, &mut exits)?;
        let mut matched = false;
        for (_, net) in fields {
            let field = net
                .field
                .ok_or_else(|| anyhow!("bind requires an io declared by this schematic"))?;
            anyhow::ensure!(
                build.current().io.get(&field) == Some(&net.id),
                "{field} is not an io of this module"
            );
            let mut found = exits.iter().filter(|(id, _)| *id == net.id);
            let Some((_, exit)) = found.next() else {
                // A connector may include spares, and an io may have
                // unused fields. Completeness is checked at the declaration.
                if matches!(io, crate::interfaces::IoValue::Net(_))
                    || build.design.ports.iter().any(|p| {
                        p.net == net.id && pf_ir::within(&p.instance, &build.current().path)
                    })
                {
                    bail!("cannot bind io {field} on {} to {target}: no port or free lead on that net",net.id);
                }
                continue;
            };
            anyhow::ensure!(
                found.next().is_none(),
                "multiple ports or leads on io {field}: bind the exact port or end"
            );
            anyhow::ensure!(
                !self.ends.contains_key(&field),
                "io {field} is already bound"
            );
            match exit {
                Exit::Port(pin) => anyhow::ensure!(
                    pf_ir::within(&pin.component, &build.current().path),
                    "{} is outside this product",
                    pin.id
                ),
                Exit::Lead(end) => {
                    let owner = &build
                        .design
                        .connections
                        .iter()
                        .find(|c| c.id == end.id)
                        .unwrap()
                        .owner;
                    if *owner == build.current().path {
                        build.bind_lead(&end.id, end.end, &field)?;
                    } else {
                        anyhow::ensure!(
                            pf_ir::within(owner, &build.current().path),
                            "{} is outside this product",
                            end.shown
                        );
                    }
                }
            }
            self.ends.insert(field, exit.clone());
            matched = true;
        }
        anyhow::ensure!(
            matched,
            "cannot bind {target}: no port or free lead on the requested io nets"
        );
        Ok(())
    }
}

fn candidates(build: &Build, value: Value, out: &mut Vec<(String, Exit)>) -> anyhow::Result<()> {
    unreached(value)?;
    let mut pin = |p: &PortValue| out.push((p.net.id.clone(), Exit::Port(p.clone())));
    if let Some(port) = value.downcast_ref::<PortValue>() {
        pin(port);
    } else if let Some(part) = value.downcast_ref::<ComponentValue>() {
        part.pins.values().for_each(pin);
    } else if let Some(group) = value.downcast_ref::<PortGroupValue>() {
        group.ports.values().for_each(pin);
    } else if let Some(param) = value.downcast_ref::<ParameterValue>() {
        param.ports.iter().for_each(pin);
    } else if let Some(parts) = ListRef::from_value(value) {
        for part in parts.iter() {
            candidates(build, part, out)?;
        }
    } else if let Some(group) = value.downcast_ref::<Bound>() {
        for exit in group.ends.values() {
            match exit {
                Exit::Port(p) => out.push((p.net.id.clone(), exit.clone())),
                Exit::Lead(end) => lead(build, end, out)?,
            }
        }
    } else if let Some(end) = value.downcast_ref::<EndValue>() {
        lead(build, end, out)?;
    } else if let Some(cable) = value.downcast_ref::<CableValue>() {
        for (_, ends) in &cable.conductors {
            if let Some(which) = build.free_end(&ends[0].id)? {
                lead(build, &ends[which], out)?;
            }
        }
    } else if let Some(c) = value.downcast_ref::<ConductorValue>() {
        let end = build
            .free_end(&c.id)?
            .ok_or_else(|| anyhow!("{} has no single free end", c.shown))?;
        lead(
            build,
            &EndValue {
                id: c.id.clone(),
                end,
                domain: c.domain.clone(),
                shown: c.shown.clone(),
            },
            out,
        )?;
    } else {
        bail!(
            "bind takes a port, a connector, a bound io or a free lead, got {}",
            value.get_type()
        );
    }
    Ok(())
}

fn lead(build: &Build, end: &EndValue, out: &mut Vec<(String, Exit)>) -> anyhow::Result<()> {
    let c = build
        .design
        .connections
        .iter()
        .find(|c| c.id == end.id)
        .ok_or_else(|| anyhow!("unknown lead {}", end.shown))?;
    let at = [&c.a, &c.b][end.end];
    if c.owner == build.current().path {
        anyhow::ensure!(
            build.free_end(&c.id)? == Some(end.end),
            "{} end {} is not free",
            end.shown,
            end.side()
        );
    } else {
        anyhow::ensure!(
            matches!(at, pf_ir::End::Io(_)),
            "{} is not a bound lead",
            end.shown
        );
    }
    out.push((c.net.clone(), Exit::Lead(end.clone())));
    Ok(())
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Land a lead of an assembly below this one on a port: stated in the
    /// layout sheet above both, since the assembly the lead leaves and the
    /// one it lands in are siblings, and neither sees the other.
    ///
    /// The lead is a free end bound to an io of its assembly. It
    /// leaves that assembly on an io net, and the port has to be on the
    /// same net, outside it: a layout sheet connects nothing. A lead no
    /// sheet lands lands where its net is reached outside, as a wiring
    /// policy finds it.
    ///
    /// # Arguments
    ///
    /// * `lead`: a bound cable interface, one field of it or an end of
    ///   a schematic cable. Groups match by field path and check each net.
    /// * `on`: a matching bound interface, a port or the first
    ///   of them no lead lands on yet.
    ///
    /// Examples:
    ///
    /// ```python
    /// land(cab.power, skid.power)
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
        if let Some(leads) = lead.downcast_ref::<Bound>() {
            unreached(on)?;
            let ports = on
                .downcast_ref::<Bound>()
                .ok_or_else(|| anyhow!("land a lead group on a bound interface"))?;
            let mut state = store.state.borrow_mut();
            for (name, source) in &leads.ends {
                let Exit::Lead(end) = source else {
                    bail!("{name} is not a lead")
                };
                let Some(Exit::Port(pin)) = ports.ends.get(name) else {
                    bail!("no matching port for lead {name}")
                };
                state
                    .build
                    .land_lead(&end.id, Some(end.end), std::slice::from_ref(&pin.id))?;
            }
            return Ok(NoneType);
        }
        let (id, which) = if let Some(end) = lead.downcast_ref::<EndValue>() {
            (end.id.clone(), Some(end.end))
        } else if let Some(conductor) = lead.downcast_ref::<ConductorValue>() {
            (conductor.id.clone(), None)
        } else {
            bail!(
                "land takes a bound lead or a cable end such as w1.b1, got {}",
                lead.get_type()
            )
        };
        let ports = globals::ports_of(on)?
            .ok_or_else(|| anyhow!("a lead lands on a port, x1.p1; got {}", on.get_type()))?;
        let mut state = store.state.borrow_mut();
        state.build.land_lead(&id, which, &ports)?;
        Ok(NoneType)
    }

    /// Bind an io to the ports or free leads it already reaches.
    /// Match a group by net, or name the exact port for each field.
    ///
    /// # Arguments
    ///
    /// * `io`: the declared interface, net or array, or a field of one.
    /// * `target`: a port, a connector or a cable with flying leads.
    /// * `kwargs`: individual ports by field name instead of a group.
    ///
    /// Examples:
    ///
    /// ```python
    /// bind(mains, L = x0_l.p1, N = x0_n.p1, PE = x0_pe.p1)
    /// bind(field, x10.face)
    /// bind(power, w304)
    /// ```
    fn bind<'v>(
        #[starlark(require = pos)] io: Value<'v>,
        #[starlark(require = pos)] target: Option<Value<'v>>,
        #[starlark(kwargs)] kwargs: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        store.layout_only(|layout| format!("bind is stated in a layout sheet, {layout}"))?;
        let mut state = store.state.borrow_mut();
        if state.build.current().aspects.contains_key("pf.location") {
            bail!("a location groups parts and has no io to bind");
        }
        let mut contexts = store.contexts.borrow_mut();
        let bindings = &mut contexts.last_mut().unwrap().bindings;
        let io = crate::interfaces::IoValue::from_value(io)?;
        let args = DictRef::from_value(kwargs).unwrap();
        if let Some(target) = target {
            anyhow::ensure!(args.is_empty(), "bind takes either a group or named fields");
            bindings.bind(&mut state.build, &io, target)?;
        } else {
            let crate::interfaces::IoValue::Bundle(bundle) = io else {
                bail!("bind requires a port or lead")
            };
            anyhow::ensure!(!args.is_empty(), "bind requires a port or lead");
            for (name, target) in args.iter() {
                let field = bundle
                    .fields
                    .get(name.unpack_str().unwrap())
                    .ok_or_else(|| anyhow!("unknown io field {name}"))?;
                bindings.bind(&mut state.build, field, target)?;
            }
        }
        Ok(NoneType)
    }
}
