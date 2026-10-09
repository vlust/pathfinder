use crate::{
    absolute, globals,
    interfaces::{Argument, ArrayType, InterfaceSpec, InterfaceValue, IoValue, TypeSpec},
    values::{ComponentValue, NetValue, PortGroupValue, PortValue},
    EvalError, RequiredIo, Store,
};
use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use pf_graph::{
    Assembly, AssemblyKind, Attributes, Branch, Gender, InstanceKind, Layout, Mating, Placement,
    Presentation, Quantity, Requirement, RouteSection,
};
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
    fmt, fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ModuleValue {
    pub path: String,
    #[allocative(skip)]
    pub io: BTreeMap<String, IoValue>,
}
starlark_simple_value!(ModuleValue);
impl fmt::Display for ModuleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "module({})", self.path)
    }
}
#[starlark_value(type = "module_instance")]
impl<'v> StarlarkValue<'v> for ModuleValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        self.io.get(name).map(|v| v.alloc(heap))
    }
    fn dir_attr(&self) -> Vec<String> {
        self.io.keys().cloned().collect()
    }
    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let name = index
            .unpack_str()
            .ok_or_else(|| starlark::Error::new_other(anyhow!("io name must be a string")))?;
        self.get_attr(name, heap).ok_or_else(|| {
            starlark::Error::new_other(anyhow!("unknown io {name} on {}", self.path))
        })
    }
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
        args.no_positional_args(eval.heap())?;
        let result = (|| -> anyhow::Result<_> {
            let store = globals::store(eval)?;
            store.require_instance()?;
            let mut params = BTreeMap::new();
            let mut name = None;
            for (key, value) in args.names_map().map_err(|e| e.into_anyhow())? {
                if key.as_str() == "name" {
                    name = Some(
                        value
                            .unpack_str()
                            .ok_or_else(|| anyhow!("module name must be a string"))?
                            .to_owned(),
                    );
                } else {
                    params.insert(
                        key.as_str().to_owned(),
                        Argument::capture(value, &store.globals, 0)?,
                    );
                }
            }
            let name = name.ok_or_else(|| anyhow!("Module call requires name="))?;
            let at = location(eval);
            let source = fs::read_to_string(&self.path)
                .map_err(|e| anyhow!("cannot read {}: {e}", self.path.display()))?;
            store.state.borrow_mut().builder.begin_instance(
                &name,
                &store.label(&self.path),
                InstanceKind::Module,
            )?;
            let result = store.evaluate_instance(
                &self.path,
                &self.path.to_string_lossy(),
                &source,
                params,
                &at,
            );
            let close = store.state.borrow_mut().builder.end_instance();
            let value = result?;
            close?;
            Ok(value)
        })();
        result
            .map(|v| eval.heap().alloc(v))
            .map_err(starlark::Error::new_other)
    }
}

/// The graph IDs a requirement is about: instance paths, port IDs, net IDs.
fn requirement_subjects(value: Value, out: &mut Vec<String>) -> anyhow::Result<()> {
    if let Some(list) = ListRef::from_value(value) {
        for item in list.iter() {
            requirement_subjects(item, out)?;
        }
    } else if let Some(component) = value.downcast_ref::<ComponentValue>() {
        out.push(component.path.clone());
    } else if let Some(module) = value.downcast_ref::<ModuleValue>() {
        out.push(module.path.clone());
    } else if let Some(port) = value.downcast_ref::<PortValue>() {
        out.push(port.id.clone());
    } else if let Some(group) = value.downcast_ref::<PortGroupValue>() {
        out.extend(group.ports.values().map(|port| port.id.clone()));
    } else if let Some(net) = value.downcast_ref::<NetValue>() {
        out.push(net.id.clone());
    } else {
        bail!(
            "require at= takes components, modules, ports, port groups, or nets; got {}",
            value.get_type()
        );
    }
    Ok(())
}

fn location(eval: &Evaluator) -> String {
    eval.call_stack_top_location()
        .map(|s| s.to_string())
        .unwrap_or_else(|| "<native>".into())
}

fn declare(store: &Store, name: &str, at: &str) -> anyhow::Result<Option<Argument>> {
    store.require_instance()?;
    ensure!(
        name != "name",
        "name is reserved for the module instance name"
    );
    let mut contexts = store.contexts.borrow_mut();
    let context = contexts.last_mut().unwrap();
    ensure!(context.declaration_sites.contains(at), "io/config must be declared by a direct top-level assignment; declarations in functions or comprehensions are not supported");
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
        TypeSpec::Scalar(name) if name == "Part" => {
            value.downcast_ref::<crate::values::PartValue>().is_some()
        }
        TypeSpec::Scalar(name) if matches!(name.as_str(), "mm" | "mm2" | "awg" | "bar" | "DN") => {
            let Ok(json) = globals::metadata(value, 0) else {
                return false;
            };
            json.get("unit").and_then(|v| v.as_str())
                == Some(if name == "awg" { "AWG" } else { name.as_str() })
                && json.get("value").is_some_and(|v| v.is_number())
        }
        TypeSpec::Scalar(name) => value.get_type() == name,
        _ => IoValue::from_value(value).is_ok_and(|value| ty.matches_io(&value)),
    }
}

fn assembly(kind: AssemblyKind, kwargs: Value, eval: &Evaluator) -> anyhow::Result<NoneType> {
    let store = globals::store(eval)?;
    store.require_instance()?;
    let attrs = Argument::capture(kwargs, &store.globals, 0)?.json(store);
    let attrs: Attributes = serde_json::from_value(attrs)?;
    let mut state = store.state.borrow_mut();
    let instance = state.builder.current_instance_mut();
    ensure!(
        instance.assembly.is_none(),
        "{} already declares an assembly",
        instance.path
    );
    instance.assembly = Some(Assembly { kind, attrs });
    Ok(NoneType)
}

/// One route point's drawn position, written either as a bare point or as a
/// record with an orientation and a label.
fn placed(
    id: &str,
    value: &serde_json::Value,
    fields: &[&str],
) -> anyhow::Result<serde_json::Map<String, serde_json::Value>> {
    if value.is_array() {
        let mut record = serde_json::Map::new();
        record.insert("at".into(), value.clone());
        return Ok(record);
    }
    let record = value
        .as_object()
        .ok_or_else(|| anyhow!("{id} must be a point or a dictionary"))?;
    for key in record.keys() {
        ensure!(
            fields.contains(&key.as_str()),
            "{id}: undeclared field {key:?}"
        );
    }
    Ok(record.clone())
}

fn label(
    record: &serde_json::Map<String, serde_json::Value>,
    id: &str,
) -> anyhow::Result<Option<String>> {
    record
        .get("label")
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow!("{id}: label must be a string"))
        })
        .transpose()
}

fn route_length(value: &serde_json::Value, id: &str) -> anyhow::Result<Quantity> {
    let record = value
        .as_object()
        .ok_or_else(|| anyhow!("{id}: length must be a quantity such as mm(600)"))?;
    let unit = record
        .get("unit")
        .and_then(|unit| unit.as_str())
        .ok_or_else(|| anyhow!("{id}: length must be a quantity such as mm(600)"))?;
    Ok(Quantity {
        value: globals::number(
            record
                .get("value")
                .ok_or_else(|| anyhow!("{id}: length must be a quantity such as mm(600)"))?,
            "length",
        )?,
        unit: unit.to_owned(),
    })
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    fn Module(path: &str, eval: &mut Evaluator) -> anyhow::Result<ModuleCallable> {
        let store = globals::store(eval)?;
        let origin = eval
            .call_stack_top_location()
            .map(|span| absolute(Path::new(span.filename())))
            .unwrap_or_else(|| store.contexts.borrow().last().unwrap().path.clone());
        Ok(ModuleCallable {
            path: store.resolve(path, &origin)?,
        })
    }

    fn Interface() -> anyhow::Result<NoneType> {
        bail!("Interface is a config type; use interface(...) to define one")
    }

    fn interface(
        #[starlark(kwargs)] kwargs: Value,
        eval: &mut Evaluator,
    ) -> anyhow::Result<InterfaceValue> {
        let store = globals::store(eval)?;
        let mut fields = BTreeMap::new();
        let mut field_order = Vec::new();
        let mut attrs = Attributes::new();
        for (key, value) in DictRef::from_value(kwargs).unwrap().iter() {
            let name = key.unpack_str().unwrap();
            ensure!(
                name != "fields",
                "fields is reserved for the interface field list"
            );
            if let Ok(ty) = TypeSpec::from_value(value, &store.globals) {
                ensure!(
                    ty.is_io(),
                    "interface field {name} must be Net, Line, interface, or array"
                );
                fields.insert(name.into(), ty);
                field_order.push(name.into());
            } else {
                attrs.insert(name.into(), globals::metadata(value, 0)?);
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
        })
    }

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

    /// Whether `value` is a connection of `type`: a net of its domain, a
    /// bundle of that interface, or an array of them. Library functions use it
    /// to check what they are handed, as `io()` does for a module.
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

    fn io<'v>(
        name: &str,
        r#type: Value<'v>,
        #[starlark(require = named, default = false)] optional: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = globals::store(eval)?;
        let at = location(eval);
        let supplied = declare(store, name, &at)?;
        let ty = TypeSpec::from_value(r#type, &store.globals)?;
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
            store.fresh_io(&ty, &format!("io.{}", globals::implicit_name(name)))?
        };
        {
            let mut state = store.state.borrow_mut();
            let owner = state.builder.current_instance().path.clone();
            state
                .builder
                .current_instance_mut()
                .io
                .insert(name.into(), value.binding());
            if supplied.is_none() && !optional {
                state.required.push(RequiredIo {
                    owner,
                    name: name.into(),
                    nets: value.nets(),
                    at,
                });
            }
        }
        store
            .contexts
            .borrow_mut()
            .last_mut()
            .unwrap()
            .exports
            .insert(name.into(), value.clone());
        Ok(value.alloc(eval.heap()))
    }

    fn config<'v>(
        name: &str,
        r#type: Value<'v>,
        #[starlark(require = named)] default: Option<Value<'v>>,
        #[starlark(require = named)] allowed: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = globals::store(eval)?;
        let at = location(eval);
        let supplied = declare(store, name, &at)?;
        let path = store.state.borrow().builder.current_instance().path.clone();
        let key = match path.split_once('/') {
            Some((_, relative)) => format!("{relative}.{name}"),
            None => name.to_owned(),
        };
        let supplied = store
            .config_overrides
            .borrow_mut()
            .remove(&key)
            .map(Argument::Json)
            .or(supplied);
        let ty = TypeSpec::from_value(r#type, &store.globals)?;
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
        ensure!(
            nullable || config_matches(&ty, value),
            "config {name:?} expects {}",
            ty.label(store)
        );
        let owned = Argument::capture(value, &store.globals, 0)?;
        store
            .state
            .borrow_mut()
            .builder
            .current_instance_mut()
            .attributes
            .insert(name.into(), owned.json(store));
        Ok(owned.alloc(eval.heap(), &store.globals))
    }

    /// How a viewer names and draws this module: what it is called (`kind`),
    /// what it is for, the drawing it opens on (`lens`), whether a parent
    /// draws it as a `box` or a `connection`, and its symbol.
    fn Presentation(
        #[starlark(require = named)] kind: Option<&str>,
        #[starlark(require = named)] purpose: Option<&str>,
        #[starlark(require = named)] lens: Option<&str>,
        #[starlark(require = named)] draw: Option<&str>,
        #[starlark(require = named)] symbol: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let text = |key: &str, value: Option<&str>| -> anyhow::Result<Option<String>> {
            value
                .map(|value| {
                    ensure!(
                        !value.trim().is_empty(),
                        "Presentation {key} must not be empty"
                    );
                    Ok(value.trim().to_owned())
                })
                .transpose()
        };
        let presentation = Presentation {
            kind: text("kind", kind)?,
            purpose: text("purpose", purpose)?,
            lens: text("lens", lens)?,
            draw: text("draw", draw)?,
        };
        let symbol = symbol
            .filter(|v| !v.is_none())
            // A module's contacts are its io leads, which the drawing resolves;
            // an anchor that reaches nothing falls back to a labelled box.
            .map(|value| globals::attach_symbol(store, value, None))
            .transpose()?
            .unwrap_or_default();
        let stated = presentation != Presentation::default();
        ensure!(
            stated || !symbol.is_empty(),
            "Presentation needs kind, purpose, lens, draw, or symbol"
        );
        if let Some(draw) = draw {
            ensure!(
                matches!(draw.trim(), "box" | "connection"),
                "unknown Presentation draw {draw:?}; expected box or connection"
            );
        }
        if let Some(lens) = lens {
            ensure!(
                globals::LENSES.contains(&lens.trim()),
                "unknown Presentation lens {lens:?}; expected {}",
                globals::LENSES.join(", ")
            );
        }
        let mut state = store.state.borrow_mut();
        let instance = state.builder.current_instance_mut();
        ensure!(
            instance.presentation.is_none() && instance.symbol.is_empty(),
            "{} already declares its Presentation",
            instance.path
        );
        if stated {
            instance.presentation = Some(presentation);
        }
        instance.symbol = symbol;
        Ok(NoneType)
    }

    /// Declare this assembly's physical layout: where its hardware sits, where
    /// the bundle divides, and which run of harness carries what.
    ///
    /// Placement coordinates are drawing coordinates. They order the sheet;
    /// they are not measured, and no length is ever read back out of them. A
    /// route's real dimension is stated on the section that has it, and stays
    /// a separate quantity from any cable's cut length.
    fn Layout(
        #[starlark(require = named)] placements: Option<Value>,
        #[starlark(require = named)] branches: Option<Value>,
        #[starlark(require = named)] sections: Option<Value>,
        #[starlark(require = named)] units: Option<&str>,
        #[starlark(require = named)] source: Option<&str>,
        #[starlark(require = named)] doc: Option<&str>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let owner = store.state.borrow().builder.current_instance().path.clone();
        // Names are written the way the assembly's own sheet writes them, and
        // resolved against it: a layout places the hardware it contains.
        let within = |name: &str| format!("{owner}/{name}");
        let entries = |value: Option<Value>,
                       label: &'static str|
         -> anyhow::Result<Vec<(String, serde_json::Value)>> {
            let Some(value) = value.filter(|v| !v.is_none()) else {
                return Ok(vec![]);
            };
            let value = globals::metadata(value, 0)?;
            let record = value
                .as_object()
                .ok_or_else(|| anyhow!("{label} must be a dictionary keyed by name"))?;
            Ok(record
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect())
        };
        let mut placed_hardware = vec![];
        for (name, value) in entries(placements, "placements")? {
            let record = placed(&name, &value, &["at", "rotation", "label"])?;
            placed_hardware.push(Placement {
                instance: within(&name),
                at: globals::point(
                    record
                        .get("at")
                        .ok_or_else(|| anyhow!("{name} needs the point it is placed at"))?,
                    &format!("placement {name}"),
                )?,
                rotation: record
                    .get("rotation")
                    .map(|value| globals::number(value, "rotation"))
                    .transpose()?
                    .unwrap_or_default(),
                label: label(&record, &name)?,
            });
        }
        let mut branch_points = vec![];
        for (id, value) in entries(branches, "branches")? {
            let record = placed(&id, &value, &["at", "label"])?;
            branch_points.push(Branch {
                at: globals::point(
                    record
                        .get("at")
                        .ok_or_else(|| anyhow!("branch {id} needs the point it is drawn at"))?,
                    &format!("branch {id}"),
                )?,
                label: label(&record, &id)?,
                id,
            });
        }
        let mut runs = vec![];
        for (id, value) in entries(sections, "sections")? {
            let record = value
                .as_object()
                .ok_or_else(|| anyhow!("route section {id} must be a dictionary"))?;
            for key in record.keys() {
                ensure!(
                    matches!(key.as_str(), "a" | "b" | "length" | "carries" | "label"),
                    "route section {id}: undeclared field {key:?}"
                );
            }
            let end = |key: &str| -> anyhow::Result<String> {
                let name = record
                    .get(key)
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| anyhow!("route section {id} needs the point it runs from and the point it runs to"))?;
                // A section ends at a branch point or at placed hardware, and
                // the two share one namespace so either can be named directly.
                if branch_points.iter().any(|branch| branch.id == name) {
                    return Ok(name.to_owned());
                }
                let placed = within(name);
                ensure!(
                    placed_hardware
                        .iter()
                        .any(|placement| placement.instance == placed),
                    "route section {id} runs to {name:?}, which this layout neither places nor declares as a branch point"
                );
                Ok(placed)
            };
            let carries = record
                .get("carries")
                .map(|value| -> anyhow::Result<Vec<String>> {
                    let list = value.as_array().ok_or_else(|| {
                        anyhow!("route section {id}: carries must be a list of instance names")
                    })?;
                    list.iter()
                        .map(|value| {
                            value.as_str().map(&within).ok_or_else(|| {
                                anyhow!("route section {id}: carries names instances")
                            })
                        })
                        .collect()
                })
                .transpose()?
                .unwrap_or_default();
            runs.push(RouteSection {
                a: end("a")?,
                b: end("b")?,
                length: record
                    .get("length")
                    .filter(|value| !value.is_null())
                    .map(|value| route_length(value, &id))
                    .transpose()?,
                carries,
                label: label(record, &id)?,
                id,
            });
        }
        let layout = Layout {
            units: units.unwrap_or("mm").to_owned(),
            placements: placed_hardware,
            branches: branch_points,
            sections: runs,
            source: source.map(str::to_owned),
            doc: doc
                .map(|text| {
                    crate::clean_doc(text).ok_or_else(|| anyhow!("Layout doc must not be empty"))
                })
                .transpose()?,
        };
        layout.check(&owner)?;
        let mut state = store.state.borrow_mut();
        let instance = state.builder.current_instance_mut();
        ensure!(
            instance.layout.is_none(),
            "{} already declares a physical layout",
            instance.path
        );
        // Where hardware sits and how it is routed is assembly data, so the
        // module has to have said which assembly it is before it draws one.
        ensure!(
            instance.assembly.is_some(),
            "a physical layout belongs to an assembly; declare {}'s assembly before its layout",
            instance.path
        );
        instance.layout = Some(layout);
        Ok(NoneType)
    }

    fn Board(#[starlark(kwargs)] kwargs: Value, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        assembly(AssemblyKind::Board, kwargs, eval)
    }
    fn Cabinet(
        #[starlark(kwargs)] kwargs: Value,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        assembly(AssemblyKind::Cabinet, kwargs, eval)
    }
    fn Harness(
        #[starlark(kwargs)] kwargs: Value,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        assembly(AssemblyKind::Harness, kwargs, eval)
    }
    fn Skid(#[starlark(kwargs)] kwargs: Value, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        assembly(AssemblyKind::Skid, kwargs, eval)
    }

    /// State that `component` is one half of a mating pair. Its pins named
    /// `<face>.*` mate with the other half whose face sits on the same nets;
    /// the pair is derived from the wiring, never named. `pinout` records the
    /// circuit-to-contact allocation both halves share.
    /// State a requirement on this module: a named check, what it is about
    /// (components, modules, ports, port groups, or nets), and its
    /// parameters. A check engine verifies it; a check nobody implements is
    /// reported insufficient rather than passed.
    fn require<'v>(
        check: &str,
        at: Value<'v>,
        #[starlark(kwargs)] params: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        ensure!(!check.trim().is_empty(), "require needs a check name");
        let mut subjects = vec![];
        requirement_subjects(at, &mut subjects)?;
        ensure!(!subjects.is_empty(), "require needs at least one subject");
        let params = globals::attributes(Some(params), "require")?;
        store
            .state
            .borrow_mut()
            .builder
            .current_instance_mut()
            .requirements
            .push(Requirement {
                check: check.trim().into(),
                at: subjects,
                params,
            });
        Ok(NoneType)
    }

    fn mate(
        component: Value,
        gender: &str,
        #[starlark(require = named, default = "face")] face: &str,
        #[starlark(require = named)] pinout: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let component = component
            .downcast_ref::<ComponentValue>()
            .ok_or_else(|| anyhow!("mate() takes a component"))?;
        let gender = match gender {
            "male" => Gender::Male,
            "female" => Gender::Female,
            _ => bail!("connector gender must be male or female"),
        };
        let pinout = pinout
            .map(|value| -> anyhow::Result<BTreeMap<String, String>> {
                let dict = DictRef::from_value(value)
                    .ok_or_else(|| anyhow!("pinout must be a dictionary"))?;
                dict.iter()
                    .map(|(key, value)| {
                        Ok((
                            key.unpack_str()
                                .ok_or_else(|| anyhow!("pinout fields must be strings"))?
                                .to_owned(),
                            value
                                .unpack_str()
                                .ok_or_else(|| anyhow!("pinout designations must be strings"))?
                                .to_owned(),
                        ))
                    })
                    .collect()
            })
            .transpose()?
            .unwrap_or_default();
        let at = location(eval);
        let mut state = store.state.borrow_mut();
        let instance = state
            .builder
            .instance_mut(&component.path)
            .ok_or_else(|| anyhow!("{} is not part of this design", component.path))?;
        let mating = instance.mating.get_or_insert_with(|| Mating::new(None));
        ensure!(
            mating.gender.is_none(),
            "{} already mates; a component has one mating face",
            component.path
        );
        mating.gender = Some(gender);
        mating.face = face.into();
        mating.pinout = pinout;
        state.mate_sites.insert(component.path.clone(), at);
        Ok(NoneType)
    }
}
