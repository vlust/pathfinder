use crate::{
    absolute, globals,
    interfaces::{Argument, ArrayType, InterfaceSpec, InterfaceValue, IoValue, TypeSpec},
    values::{CableValue, ComponentValue, ConductorValue, PortValue},
    EvalError, Store,
};
use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use pf_ir::Attributes;
use starlark::{
    environment::GlobalsBuilder,
    eval::{Arguments, Evaluator},
    starlark_module, starlark_simple_value,
    values::{
        dict::DictRef, list::ListRef, none::NoneType, starlark_value, Heap, NoSerialize,
        ProvidesStaticType, StarlarkPagablePanic, StarlarkValue, Value, ValueLike,
    },
};
use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

/// The aspect a module's io declarations are recorded under: each io's type
/// by name and whether it may be left unbound. The nets themselves are the
/// instance's `io`; this is what an interface check reads beside them.
pub(crate) const IO_ASPECT: &str = "pf.io";

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ModuleValue {
    pub path: String,
    #[allocative(skip)]
    pub io: BTreeMap<String, IoValue>,
    /// What a layout sheet above reaches through it, by the name the
    /// module's schematic binds: every part of a plain module; of an
    /// assembly, what its layout sheet exposes, with only its exposed ports.
    #[allocative(skip)]
    pub parts: BTreeMap<String, Reached>,
    /// The assembly's name, where the module has a layout sheet: a layout
    /// sheet above places it whole and reaches only `parts`.
    pub assembly: Option<String>,
}
starlark_simple_value!(ModuleValue);

/// A part of a module, as a layout sheet above it reaches it.
#[derive(Debug, Clone)]
pub(crate) enum Reached {
    Component(ComponentValue),
    /// A part of an assembly, with what it exposes.
    Exposed(crate::layout::ExposedPart),
    /// A module inside an assembly, with what of it the assembly exposes.
    ExposedModule(crate::layout::ExposedModule),
    Cable(CableValue),
    Conductor(ConductorValue),
    Module(ModuleValue),
    /// Parts a sheet holds by key, `terminals["7"]`, or in order.
    Dict(BTreeMap<String, Reached>),
    List(Vec<Reached>),
}

impl Reached {
    /// The part `value` is, if it is one.
    pub fn of(value: Value) -> Option<Self> {
        if let Some(part) = value.downcast_ref::<ComponentValue>() {
            return Some(Self::Component(part.clone()));
        }
        if let Some(part) = value.downcast_ref::<crate::layout::ExposedPart>() {
            return Some(Self::Exposed(part.clone()));
        }
        if let Some(module) = value.downcast_ref::<crate::layout::ExposedModule>() {
            return Some(Self::ExposedModule(module.clone()));
        }
        // A dict or a list of parts, and nothing else, is reached by key.
        if let Some(dict) = DictRef::from_value(value) {
            let parts = (dict.iter())
                .map(|(key, value)| Some((key.unpack_str()?.to_owned(), Self::of(value)?)))
                .collect::<Option<BTreeMap<_, _>>>()?;
            return (!parts.is_empty()).then_some(Self::Dict(parts));
        }
        if let Some(list) = ListRef::from_value(value) {
            let parts = (list.iter()).map(Self::of).collect::<Option<Vec<_>>>()?;
            return (!parts.is_empty()).then_some(Self::List(parts));
        }
        if let Some(cable) = value.downcast_ref::<CableValue>() {
            return Some(Self::Cable(cable.clone()));
        }
        if let Some(conductor) = value.downcast_ref::<ConductorValue>() {
            return Some(Self::Conductor(conductor.clone()));
        }
        value
            .downcast_ref::<ModuleValue>()
            .map(|module| Self::Module(module.clone()))
    }

    /// What of it the assembly `assembly` exposes: a part with the ports
    /// among `ports`, a conductor among `conductors`. None when nothing is.
    pub fn exposed(&self, assembly: &str, ports: &[String], conductors: &[String]) -> Option<Self> {
        match self {
            Self::Component(part) => {
                let pins: BTreeMap<String, PortValue> = (part.pins.iter())
                    .filter(|(_, port)| ports.contains(&port.id))
                    .map(|(name, port)| (name.clone(), port.clone()))
                    .collect();
                let parameters = (part.parameters.iter())
                    .filter(|(_, markings)| markings.iter().all(|m| pins.contains_key(m)))
                    .map(|(name, markings)| (name.clone(), markings.clone()))
                    .collect();
                (!pins.is_empty()).then(|| {
                    Self::Exposed(crate::layout::ExposedPart {
                        part: ComponentValue {
                            path: part.path.clone(),
                            pins,
                            parameters,
                        },
                        assembly: assembly.to_owned(),
                    })
                })
            }
            // What a child assembly exposes, this one exposes again only
            // where its own layout sheet says so.
            Self::Exposed(exposed) => {
                Self::Component(exposed.part.clone()).exposed(assembly, ports, conductors)
            }
            Self::Conductor(conductor) => conductors.contains(&conductor.id).then(|| self.clone()),
            // A cable is reached for the leads it exposes.
            Self::Cable(cable) => (cable.conductors.iter())
                .any(|(_, [a, _])| conductors.contains(&a.id))
                .then(|| self.clone()),
            // A module inside it is reached for its parts that are.
            Self::Module(module) => {
                let parts: BTreeMap<String, Reached> = (module.parts.iter())
                    .filter_map(|(name, part)| {
                        Some((name.clone(), part.exposed(assembly, ports, conductors)?))
                    })
                    .collect();
                (!parts.is_empty()).then(|| {
                    Self::ExposedModule(crate::layout::ExposedModule {
                        module: ModuleValue {
                            parts,
                            ..module.clone()
                        },
                        assembly: assembly.to_owned(),
                    })
                })
            }
            Self::ExposedModule(exposed) => {
                Self::Module(exposed.module.clone()).exposed(assembly, ports, conductors)
            }
            // What is exposed of them, under the same keys.
            Self::Dict(parts) => {
                let parts: BTreeMap<String, Reached> = (parts.iter())
                    .filter_map(|(key, part)| {
                        Some((key.clone(), part.exposed(assembly, ports, conductors)?))
                    })
                    .collect();
                (!parts.is_empty()).then_some(Self::Dict(parts))
            }
            Self::List(parts) => {
                let parts: Vec<Reached> = (parts.iter())
                    .filter_map(|part| part.exposed(assembly, ports, conductors))
                    .collect();
                (!parts.is_empty()).then_some(Self::List(parts))
            }
        }
    }

    pub(crate) fn alloc<'v>(&self, heap: Heap<'v>) -> Value<'v> {
        match self {
            Self::Component(part) => heap.alloc(part.clone()),
            Self::Exposed(part) => heap.alloc(part.clone()),
            Self::ExposedModule(module) => heap.alloc(module.clone()),
            Self::Dict(parts) => heap.alloc(starlark::values::dict::AllocDict(
                parts
                    .iter()
                    .map(|(key, part)| (key.as_str(), part.alloc(heap))),
            )),
            Self::List(parts) => heap.alloc(starlark::values::list::AllocList(
                parts.iter().map(|part| part.alloc(heap)),
            )),
            Self::Cable(cable) => heap.alloc(cable.clone()),
            Self::Conductor(conductor) => heap.alloc(conductor.clone()),
            Self::Module(module) => heap.alloc(module.clone()),
        }
    }
}
impl fmt::Display for ModuleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "module({})", self.path)
    }
}
/// A module instance as its parent holds it: what it is, for a requirement
/// to name. Its io is not read from it: as in Zener, the parent makes every
/// net and passes it, so it already holds what the child is on.
#[starlark_value(type = "module_instance")]
impl<'v> StarlarkValue<'v> for ModuleValue {
    /// In a layout sheet, a part of a plain module, `m1.q1`, which that
    /// sheet places and wires; of an assembly, only what it exposes, and
    /// anything else a value that is the error saying so. In a schematic,
    /// nothing: it reads nothing off a child.
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        crate::layout::reading()?;
        if let Some(part) = self.parts.get(attribute) {
            return Some(part.alloc(heap));
        }
        let assembly = self.assembly.as_ref()?;
        let exposes: Vec<&str> = self.parts.keys().map(String::as_str).collect();
        Some(heap.alloc(crate::layout::Hidden {
            message: format!(
                "{attribute} of {assembly} is not reached: {assembly} is an assembly, and a layout sheet above it places it whole and reaches only what it exposes, {}",
                if exposes.is_empty() {
                    "which is nothing".to_owned()
                } else {
                    exposes.join(", ")
                }
            ),
        }))
    }

    fn dir_attr(&self) -> Vec<String> {
        if crate::layout::reading().is_none() {
            return vec![];
        }
        self.parts.keys().cloned().collect()
    }

    fn at(&self, index: Value<'v>, _heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        Err(starlark::Error::new_other(anyhow!(
            "{index} is not read off {}: the sheet that makes a module makes the net and passes it",
            self.path
        )))
    }
}

/// Each library type among `args`, by the frozen value it is, and the
/// name of the type it makes: `abb.OT40F3`. A function that does not
/// describe itself is left unnamed.
fn described_types<'v>(
    values: Vec<Value<'v>>,
    eval: &mut Evaluator<'v, '_, '_>,
) -> anyhow::Result<Vec<(starlark::values::FrozenValue, String)>> {
    fn walk<'v>(value: Value<'v>, out: &mut Vec<Value<'v>>, depth: usize) {
        if depth > 64 {
            return;
        }
        if value.get_type() == "function" && value.unpack_frozen().is_some() {
            out.push(value);
        } else if let Some(list) = ListRef::from_value(value) {
            list.iter().for_each(|v| walk(v, out, depth + 1));
        } else if let Some(tuple) = starlark::values::tuple::TupleRef::from_value(value) {
            tuple.iter().for_each(|v| walk(v, out, depth + 1));
        } else if let Some(dict) = DictRef::from_value(value) {
            dict.values().for_each(|v| walk(v, out, depth + 1));
        }
    }
    let mut found = vec![];
    for value in values {
        walk(value, &mut found, 0);
    }
    let mut named = vec![];
    for value in found {
        let described = eval.eval_function(
            value,
            &[Value::new_none()],
            &[("describe", Value::new_bool(true))],
        );
        let name = (described.ok())
            .and_then(|d| DictRef::from_value(d)?.get_str("name"))
            .and_then(|name| name.unpack_str().map(str::to_owned));
        if let (Some(frozen), Some(name)) = (value.unpack_frozen(), name) {
            named.push((frozen, name));
        }
    }
    Ok(named)
}

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ModuleCallable {
    pub path: PathBuf,
}
starlark_simple_value!(ModuleCallable);
impl fmt::Display for ModuleCallable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Module({})", self.path.display())
    }
}
#[starlark_value(type = "module")]
impl<'v> StarlarkValue<'v> for ModuleCallable {
    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let result = (|| -> anyhow::Result<_> {
            // The type each library type passed makes, as it describes
            // itself: read before the store is held.
            let passed = (args.names_map().map_err(|e| e.into_anyhow())?)
                .into_iter()
                .map(|(_, value)| value)
                .collect();
            let types = described_types(passed, eval)?;
            let store = globals::store(eval)?;
            store.require_instance()?;
            store.schematic_only(|schematic| {
                format!("a module is made in the schematic, {schematic}: a layout sheet places and wires what its schematic makes")
            })?;
            let mut params = BTreeMap::new();
            // A module instance takes an explicit name, first or as `name =`:
            // its children need their paths while it is being evaluated, so
            // it cannot wait for the variable it is assigned to.
            let positions: Vec<_> = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .collect();
            ensure!(
                positions.len() <= 1,
                "a module instance takes at most one positional argument, its name"
            );
            let mut name = positions
                .first()
                .map(|value| {
                    value
                        .unpack_str()
                        .map(str::to_owned)
                        .ok_or_else(|| anyhow!("module name must be a string"))
                })
                .transpose()?;
            let named = args.names_map().map_err(|e| e.into_anyhow())?;
            for (key, value) in &named {
                if key.as_str() == "name" {
                    ensure!(name.is_none(), "the module instance is named twice");
                    name = Some(
                        value
                            .unpack_str()
                            .ok_or_else(|| anyhow!("module name must be a string"))?
                            .to_owned(),
                    );
                }
            }
            let name = name.ok_or_else(|| anyhow!("a module instance needs a name"))?;
            for (key, value) in named {
                if key.as_str() == "name" {
                    continue;
                }
                let mut captured = Argument::capture(value, &store.globals, 0)
                    .map_err(|e| anyhow!("{}: {e}", key.as_str()))?;
                // A library's type passed is recorded as the type it makes.
                captured.name_types(&|ty| {
                    (types.iter())
                        .find(|(value, _)| value.to_value().ptr_eq(ty.to_value()))
                        .map(|(_, name)| name.clone())
                });
                params.insert(key.as_str().to_owned(), captured);
            }
            let at = globals::location(eval);
            let source = crate::cache::read_to_string(&self.path)
                .map_err(|e| anyhow!("cannot read {}: {e}", self.path.display()))?;
            let line = globals::sheet_line(eval);
            let path = store.state.borrow_mut().build.begin_module(
                &name,
                &store.label(&self.path),
                &line,
            )?;
            if let Some(lines) = globals::sheet_lines(eval) {
                store.state.borrow_mut().written.insert(path, lines);
            }
            let result = store
                .evaluate_instance(
                    &self.path,
                    &self.path.to_string_lossy(),
                    &source,
                    params,
                    &at,
                )
                .and_then(|value| {
                    // What the sheet passed, checked once it is all there.
                    store.state.borrow_mut().build.close()?;
                    Ok(value)
                });
            store.state.borrow_mut().build.end_module();
            // A library's module fails at the sheet line that called it.
            let library = store.label(&self.path).starts_with('@');
            Ok(result.map_err(|e| if library { e.at_call(&line) } else { e })?)
        })();
        result
            .map(|v| eval.heap().alloc(v))
            .map_err(starlark::Error::new_other)
    }
}

/// An io or config is written `x = io(T)` or `x = io("x", T)`: its name is
/// given, or it is the variable's.
fn declared<'v>(
    what: &str,
    first: Value<'v>,
    second: Option<Value<'v>>,
    store: &Store,
    eval: &Evaluator<'v, '_, '_>,
) -> anyhow::Result<(String, Value<'v>, String)> {
    store.require_instance()?;
    let at = globals::location(eval);
    let assigned = store.assigned_name(eval);
    ensure!(
        assigned.is_some(),
        "{what} must be declared by a direct top-level assignment; declarations in functions or comprehensions are not supported"
    );
    let (name, ty) = match (first.unpack_str(), second) {
        (Some(name), Some(ty)) => (name.to_owned(), ty),
        (None, None) => (assigned.unwrap(), first),
        (Some(_), None) => bail!("{what} needs a type: {what}(type) or {what}(name, type)"),
        (None, Some(_)) => bail!("the {what} name must be a string"),
    };
    ensure!(
        name != "name",
        "name is reserved for the module instance name"
    );
    Ok((name, ty, at))
}

/// Record the declaration and take what the caller passed for it.
fn declare(store: &Store, name: &str) -> anyhow::Result<Option<Argument>> {
    let mut contexts = store.contexts.borrow_mut();
    let context = contexts.last_mut().unwrap();
    ensure!(
        context.declared.insert(name.into()),
        "duplicate io/config declaration {name}"
    );
    Ok(context.args.get(name).cloned())
}

fn config_matches(ty: &TypeSpec, value: Value) -> bool {
    match ty {
        TypeSpec::Scalar(name) if name == "str" => value.unpack_str().is_some(),
        TypeSpec::Scalar(name) if name == "Interface" => {
            value.downcast_ref::<InterfaceValue>().is_some()
        }
        TypeSpec::Scalar(name) if crate::units::named(name).is_some() => {
            let kind = crate::units::named(name).map_or("", |unit| unit.kind);
            globals::metadata(value, 0, false)
                .is_ok_and(|json| crate::units::is_quantity_of(&json, kind))
        }
        TypeSpec::Scalar(name) => value.get_type() == name,
        _ => IoValue::from_value(value).is_ok_and(|value| ty.matches_io(&value)),
    }
}

/// A type of the tree as it describes itself: its name and the names of
/// the types it is under, the most general first, ending with its own.
/// None for what is no such type.
fn lineage<'v>(
    value: Value<'v>,
    eval: &mut Evaluator<'v, '_, '_>,
) -> Option<(String, Vec<String>)> {
    if value.get_type() != "function" {
        return None;
    }
    let described = eval
        .eval_function(
            value,
            &[Value::new_none()],
            &[("describe", Value::new_bool(true))],
        )
        .ok()?;
    let described = DictRef::from_value(described)?;
    let name = described.get_str("name")?.unpack_str()?.to_owned();
    let record = described.get_str("type")?;
    let record = DictRef::from_value(record)?;
    let lineage = match record.get_str("lineage").and_then(ListRef::from_value) {
        Some(list) => list
            .iter()
            .filter_map(|v| v.unpack_str().map(str::to_owned))
            .collect(),
        None => vec![name.clone()],
    };
    Some((name, lineage))
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// A sheet as a constructor: calling it evaluates the sheet under a new
    /// child instance.
    ///
    /// The call takes the child's `name` and, by keyword, a value for each of
    /// its `config` parameters and a net or interface instance for each of
    /// its `io`, which the calling sheet makes: as in Zener, the parent makes
    /// every net and passes it to each child on it, and nothing is read off
    /// a child. An io not passed stops the build at the call, unless it is
    /// `optional`. Each call evaluates in a fresh environment; lists and
    /// dicts passed as config are copied, never shared. The returned handle
    /// names the instance, for a requirement; it gives no io. A relative path is
    /// resolved from the file that calls `Module`; `//` from the root
    /// sheet's directory; `@pf/` from the standard library; `@name/` from the
    /// library of that name in the nearest `pathfinder.json`. A loaded file
    /// may make a constructor but not call it at load time.
    ///
    /// # Arguments
    ///
    /// * `path`: the sheet, as a load path.
    ///
    /// Examples:
    ///
    /// ```python
    /// CabinetModule = Module("cabinet.star")
    /// cab = CabinetModule(name = "CAB-1", n_terminals = 10, x10 = field)
    /// ```
    fn Module(path: &str, eval: &mut Evaluator) -> anyhow::Result<ModuleCallable> {
        let store = globals::store(eval)?;
        store.schematic_only(|schematic| {
            format!("Module is the schematic's, {schematic}: a layout sheet places and wires what its schematic makes")
        })?;
        let origin = eval
            .call_stack_top_location()
            .map(|span| absolute(Path::new(span.filename())))
            .unwrap_or_else(|| store.contexts.borrow().last().unwrap().path.clone());
        let path = store.resolve(path, &origin)?;
        ensure!(
            !crate::layout::is_layout_sheet(&path),
            "{}",
            crate::layout::not_a_sheet(&path)
        );
        Ok(ModuleCallable { path })
    }

    /// The type of a config parameter that takes an interface, as in
    /// `ITF = config(Interface)`. It is a type only; calling it is an error.
    ///
    /// Examples:
    ///
    /// ```python
    /// ITF = config("ITF", Interface)
    /// ```
    fn Interface() -> anyhow::Result<NoneType> {
        bail!("Interface is a config type; use interface(...) to define one")
    }

    /// Define an interface: a nominal type of named connections.
    ///
    /// A field given a net type, another interface or an `array` is a
    /// connection; any other value is metadata, read back as an attribute,
    /// `ITF.cable.gauge`. Two definitions with the same fields are different
    /// types, so a shared one lives in a loaded library. Calling the type
    /// makes an instance: with no fields, a fresh net for each named after
    /// the instance (`Rtd2Wire("RTD")`); with some, a view over those nets,
    /// fresh ones for the rest. `ITF.fields` lists the fields in order,
    /// `ITF.name` is the name it is exported under and `ITF.declared` where
    /// it is declared; an instance gives its interface back as
    /// `x.interface`. In the design each field is its own net.
    ///
    /// # Arguments
    ///
    /// * `kwargs`: each field by name: a net type, an interface, an `array`,
    ///   or metadata.
    ///
    /// Examples:
    ///
    /// ```python
    /// Rtd2Wire = interface(p = Net, n = Net)
    /// temperature = Rtd2Wire()
    /// ```
    fn interface(
        #[starlark(kwargs)] kwargs: Value,
        eval: &mut Evaluator,
    ) -> anyhow::Result<InterfaceValue> {
        let store = globals::store(eval)?;
        store.schematic_only(|schematic| {
            format!(
                "an interface is defined in the schematic, {schematic}, or in a library it loads"
            )
        })?;
        let mut fields = BTreeMap::new();
        let mut field_order = Vec::new();
        let mut attrs = Attributes::new();
        for (key, value) in DictRef::from_value(kwargs).unwrap().iter() {
            let name = key.unpack_str().unwrap();
            ensure!(
                !["fields", "name", "declared", "interface"].contains(&name),
                "{name} is reserved: an interface's fields are its field list, its name the one a sheet exports it as, \
                 declared where it is declared, and an instance's interface the interface it is of"
            );
            if let Ok(ty) = TypeSpec::from_value(value, &store.globals) {
                ensure!(
                    ty.is_io(),
                    "interface field {name} must be Net, Line, interface, or array"
                );
                fields.insert(name.into(), ty);
                field_order.push(name.into());
            } else {
                attrs.insert(name.into(), globals::metadata(value, 0, false)?);
            }
        }
        let span = eval
            .call_stack_top_location()
            .ok_or_else(|| anyhow!("interface requires a source location"))?;
        let label = store.label(&absolute(Path::new(span.filename())));
        let key = format!(
            "{label}{}",
            span.to_string()
                .strip_prefix(span.filename())
                .unwrap_or_default()
        );
        Ok(InterfaceValue {
            spec: InterfaceSpec {
                key,
                fields,
                field_order,
                attrs,
            },
            name: Default::default(),
        })
    }

    /// A fixed number of connections of one type, indexed and sliced like a
    /// list.
    ///
    /// # Arguments
    ///
    /// * `type`: `Net`, `Line`, an interface or another array.
    /// * `n`: how many.
    ///
    /// Examples:
    ///
    /// ```python
    /// x = io(array(Net, 8))
    /// Component("X", ports = {str(i + 1): x[i] for i in range(8)})
    /// ```
    fn array(r#type: Value, n: i32, eval: &mut Evaluator) -> anyhow::Result<ArrayType> {
        ensure!(n >= 0, "array length must be nonnegative");
        let element = TypeSpec::from_value(r#type, &globals::store(eval)?.globals)?;
        ensure!(
            element.is_io(),
            "array elements must be Net, Line, interface, or array"
        );
        Ok(ArrayType {
            element,
            len: n as usize,
        })
    }

    /// Whether `value` is a connection of `type`: a net of its domain, an
    /// instance of that interface, or an array of them. Library functions use
    /// it to check what they are handed, as `io()` does for a module.
    ///
    /// # Arguments
    ///
    /// * `value`: what was handed over.
    /// * `type`: `Net`, `Line`, an interface or an array.
    ///
    /// Examples:
    ///
    /// ```python
    /// check(conforms(face, ITF), "face must be a " + str(ITF))
    /// ```
    fn conforms<'v>(
        value: Value<'v>,
        r#type: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<bool> {
        let store = globals::store(eval)?;
        let ty = TypeSpec::from_value(r#type, &store.globals)?;
        ensure!(
            ty.is_io(),
            "conforms requires Net, Line, interface, or array"
        );
        Ok(IoValue::from_value(value).is_ok_and(|value| ty.matches_io(&value)))
    }

    /// Declare a connection of this module: what it shows the outside.
    ///
    /// It takes a type: `Net`, `Line`, an interface or an array of one. What
    /// of the module the outside lands on is said in its layout sheet, with
    /// `expose(...)`.
    ///
    /// Each field is a net. The caller passes it, and the field is that net,
    /// checked against the declared type. An io the caller does not pass
    /// stops the build at the call, unless it is `optional`: then, as for
    /// every io of the root sheet built on its own, a net is made for it,
    /// owned by the caller and named after the child and the field
    /// (`plant/net:CAB-1.x10.loop_p`), and nothing outside reads it. Where an io is reached is derived from the ports on its net
    /// inside and outside the module. `io` is a top-level assignment; the
    /// variable names it unless a name is given.
    ///
    /// # Arguments
    ///
    /// * `first`: the type, or the name when a type follows.
    /// * `second`: the type, when `first` is the name.
    /// * `optional`: the caller may leave it unbound without being reported.
    ///
    /// Examples:
    ///
    /// ```python
    /// x10 = io(Field)
    /// spare = io("spare", Net, optional = True)
    /// ```
    fn io<'v>(
        first: Value<'v>,
        second: Option<Value<'v>>,
        #[starlark(require = named, default = false)] optional: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = globals::store(eval)?;
        store.schematic_only(|schematic| {
            format!("io is declared in the schematic, {schematic}: a layout sheet says what of it the outside reaches with expose(...)")
        })?;
        let (name, ty, at) = declared("io", first, second, store, eval)?;
        let supplied = declare(store, &name)?;
        let ty = TypeSpec::from_value(ty, &store.globals).map_err(|_| {
            anyhow!(
                "io takes a type: Net, Line, an interface or an array; got {}",
                ty.get_type()
            )
        })?;
        ensure!(ty.is_io(), "io requires Net, Line, interface, or array");
        let value = if let Some(value) = &supplied {
            let value = IoValue::from_value(value.alloc(eval.heap(), &store.globals))?;
            if !ty.matches_io(&value) {
                return Err(EvalError::new(
                    &store.contexts.borrow().last().unwrap().called_at,
                    format!(
                        "interface mismatch for io {name:?}: expected {} (declared at {at})",
                        ty.label(store)
                    ),
                )
                .into());
            }
            value
        } else {
            // As in Zener: the parent makes every net and passes it. An io
            // it does not pass stops the build at the line that made the
            // module, unless the io may be left so; the root, built on its
            // own, gets a net or an interface made for every io.
            let root = store.state.borrow().build.is_root();
            if !root && !optional {
                let path = store.state.borrow().build.current().path.clone();
                return Err(EvalError::new(
                    &store.contexts.borrow().last().unwrap().called_at,
                    format!(
                        "{path} needs io {name}, and it is not passed; the sheet that makes {path} makes the net and passes it, unless the io is optional (declared at {at})"
                    ),
                )
                .into());
            }
            store.fresh_io(&ty, &pf_ir::escape(&name), true)?
        };
        ty.classify(&value, eval)?;
        {
            let mut fields = vec![];
            value.fields(&name, &mut fields);
            let label = ty.label(store);
            let order: Vec<String> = fields.iter().map(|(field, _)| field.clone()).collect();
            let mut state = store.state.borrow_mut();
            let instance = state.build.current_mut();
            for (field, net) in fields {
                let net = net.id;
                instance.io.insert(field, net);
            }
            let declared = instance
                .aspects
                .entry(IO_ASPECT.into())
                .or_insert_with(|| serde_json::json!({}));
            // Where it stands among the module's io, and its fields in the
            // interface's order: the order the sheet declares them in, which a
            // map of names does not keep.
            let at = declared.as_object().map_or(0, |io| io.len());
            declared[&name] = serde_json::json!({"type": label, "at": at, "fields": order});
            if optional {
                declared[&name]["optional"] = true.into();
            }
        }
        store
            .contexts
            .borrow_mut()
            .last_mut()
            .unwrap()
            .exports
            .insert(name, value.clone());
        Ok(value.alloc(eval.heap()))
    }

    /// Declare a parameter of this module, given by the caller as a keyword
    /// or from the command line with `--config CAB-1.n=10`.
    ///
    /// A config is `str`, `int`, `float`, `bool`, `list`, `dict`, a
    /// quantity type, `Interface`, or a type of the tree, a generic such as
    /// `SWITCH_DISCONNECTOR`: it then takes that type or any type under it,
    /// the part a sheet chose for the module to make, which the design
    /// records by the type's name. It is a top-level assignment;
    /// the variable names it unless a name is given. `None` is accepted when
    /// the default or the allowed values permit it.
    ///
    /// # Arguments
    ///
    /// * `first`: the type, or the name when a type follows.
    /// * `second`: the type, when `first` is the name.
    /// * `default`: the value when nobody gives one.
    /// * `allowed`: the only values it may take.
    ///
    /// Examples:
    ///
    /// ```python
    /// n_probes = config(int, default = 1, allowed = [1, 2, 3, 4])
    /// switch = config(SwitchDisconnector3P, default = SwitchDisconnector3P)
    /// ```
    fn config<'v>(
        first: Value<'v>,
        second: Option<Value<'v>>,
        #[starlark(require = named)] default: Option<Value<'v>>,
        #[starlark(require = named)] allowed: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        // A library's type as its default is recorded as the type it makes.
        let types = described_types(default.into_iter().collect(), eval)?;
        // A config of a type of the tree takes it or a type under it.
        let generic = lineage(second.unwrap_or(first), eval);
        // The store outlives this call, so the type passed can be described.
        let store: &Store = (eval.extra)
            .and_then(|extra| extra.downcast_ref::<Store>())
            .ok_or_else(|| anyhow!("Pathfinder evaluator context is missing"))?;
        store.schematic_only(|schematic| {
            format!("config is declared in the schematic, {schematic}, and read here by its name")
        })?;
        let (name, ty, _) = declared("config", first, second, store, eval)?;
        let supplied = declare(store, &name)?;
        let path = store.state.borrow().build.current().path.clone();
        let key = match path.split_once('/') {
            Some((_, relative)) => format!("{relative}.{name}"),
            None => name.clone(),
        };
        let supplied = store
            .config_overrides
            .borrow_mut()
            .remove(&key)
            .map(Argument::Json)
            .or(supplied);
        let ty = match &generic {
            Some(_) => None,
            None => Some(TypeSpec::from_value(ty, &store.globals)?),
        };
        let supplied_argument = supplied.clone();
        let value = match supplied {
            Some(value) => value.alloc(eval.heap(), &store.globals),
            None => default.ok_or_else(|| anyhow!("missing required config {name:?}"))?,
        };
        let allowed = allowed
            .map(|v| ListRef::from_value(v).ok_or_else(|| anyhow!("allowed must be a list")))
            .transpose()?;
        if let Some(allowed) = allowed {
            let mut matched = false;
            for choice in allowed.iter() {
                matched |= value.equals(choice).map_err(|e| e.into_anyhow())?;
            }
            ensure!(matched, "config {name:?} is not one of its allowed values");
        }
        let nullable = value.is_none()
            && (default.is_some_and(|v| v.is_none())
                || allowed.is_some_and(|values| values.iter().any(|v| v.is_none())));
        match (&ty, &generic) {
            (Some(ty), _) => ensure!(
                nullable || config_matches(ty, value),
                "config {name:?} expects {}",
                ty.label(store)
            ),
            (None, Some((generic, _))) if !nullable => match lineage(value, eval) {
                Some((passed, lineage)) => ensure!(
                    lineage.contains(generic),
                    "config {name:?} takes {generic} or a type under it; {passed} is under {}",
                    lineage[..lineage.len().saturating_sub(1)].join(" > ")
                ),
                None => bail!(
                    "config {name:?} takes {generic} or a type under it, got {}",
                    value.get_type()
                ),
            },
            _ => {}
        }
        // What was passed is recorded as the parent named it; a default
        // as this sheet does.
        let owned = match supplied_argument {
            Some(argument) => argument,
            None => {
                let mut owned = Argument::capture(value, &store.globals, 0)?;
                owned.name_types(&|ty| {
                    (types.iter())
                        .find(|(value, _)| value.to_value().ptr_eq(ty.to_value()))
                        .map(|(_, name)| name.clone())
                });
                owned
            }
        };
        store
            .state
            .borrow_mut()
            .build
            .current_mut()
            .attributes
            .insert(name, owned.json(store));
        Ok(owned.alloc(eval.heap(), &store.globals))
    }
}
