// starlark_module emits wrappers for the public Component keyword signature.
#![allow(clippy::too_many_arguments)]

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, ensure, Context};
use pf_assemblies::Domain;
use pf_ir::Attributes;
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module,
    values::{
        dict::DictRef,
        list::ListRef,
        none::NoneType,
        structs::{AllocStruct, StructRef},
        tuple::TupleRef,
        Heap, Value, ValueLike,
    },
};

use crate::{
    build::{check_aspect_name, ComponentSpec, OwnNet, PinNet},
    interfaces::BundleValue,
    modules::ModuleValue,
    values::{ComponentValue, NetType, NetValue, NotConnectedValue, PortGroupValue, PortValue},
    Diagnostic, EvalError, Level, Store,
};

pub(crate) fn store<'a>(eval: &'a Evaluator<'_, '_, '_>) -> anyhow::Result<&'a Store> {
    eval.extra
        .and_then(|extra| extra.downcast_ref::<Store>())
        .ok_or_else(|| anyhow!("Pathfinder evaluator context is missing"))
}

pub(crate) fn location(eval: &Evaluator) -> String {
    eval.call_stack_top_location()
        .map(|s| s.to_string())
        .unwrap_or_else(|| "<native>".into())
}

/// A class is one word a pass compares for equality: lowercase letters,
/// digits and hyphens, starting with a letter.
pub(crate) fn check_class(class: &str) -> anyhow::Result<()> {
    let mut chars = class.chars();
    ensure!(
        chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "a net class is one lowercase word such as \"dc24v\" or \"pe\", got {class:?}"
    );
    Ok(())
}

/// Give `net` the class `class`. A net keeps the first class stated for it,
/// and a second, different one is reported where it was stated: the design
/// still builds, and the net is still the net it was.
pub(crate) fn classify(net: &NetValue, class: &str, eval: &Evaluator) -> anyhow::Result<()> {
    let store = store(eval)?;
    let mut state = store.state.borrow_mut();
    if let Err(held) = state.build.classify(&net.id, class) {
        state.diagnostics.push(Diagnostic {
            level: Level::Warning,
            at: location(eval),
            message: format!(
                "{} is {held} and is used here as {class}; it stays {held}",
                net.id
            ),
        });
    }
    Ok(())
}

/// Make a net in the module being evaluated. A string is the author's own
/// name; a list is the parts of a name Pathfinder composes, escaped before
/// they are joined; with neither, the net takes the name of the top-level
/// variable it is assigned to, and a net nothing names is an error.
pub(crate) fn net(domain: &str, name: Option<Value>, eval: &Evaluator) -> anyhow::Result<NetValue> {
    let store = store(eval)?;
    store.require_instance()?;
    let name = name.filter(|v| !v.is_none());
    let assigned = if name.is_none() {
        Some(store.assigned_name(eval).ok_or_else(|| {
            anyhow!("a net needs a name: assign it to a top-level variable or pass one; a net made in a function or a loop takes an explicit name")
        })?)
    } else {
        None
    };
    let mut state = store.state.borrow_mut();
    match (name, assigned) {
        (_, Some(assigned)) => state.build.authored_net(domain, &assigned),
        (Some(value), None) => {
            if let Some(text) = value.unpack_str() {
                return state.build.authored_net(domain, text);
            }
            let parts = ListRef::from_value(value)
                .ok_or_else(|| anyhow!("a net name must be a string or a list of name parts"))?;
            ensure!(!parts.is_empty(), "a net name needs at least one part");
            let joined = parts
                .iter()
                .map(|part| {
                    part.unpack_str()
                        .map(pf_ir::escape)
                        .ok_or_else(|| anyhow!("net name parts must be strings"))
                })
                .collect::<anyhow::Result<Vec<_>>>()?
                .join(".");
            state.build.composed_net(domain, &joined)
        }
        (None, None) => unreachable!("an unnamed net was refused above"),
    }
}

/// A connection is made to a net, and a port stands for the net it is on.
pub(crate) fn net_value(value: Value) -> anyhow::Result<NetValue> {
    if let Some(port) = value.downcast_ref::<PortValue>() {
        return Ok(port.net.clone());
    }
    value.downcast_ref::<NetValue>().cloned().ok_or_else(|| {
        anyhow!(
            "expected a net or a component port; got {}",
            value.get_type()
        )
    })
}

/// Bound recursion so cyclic or excessively nested metadata produces a source
/// error. Check numbers and dict keys before JSON can coerce them to null/string.
/// With `handles`, a net, port, component or module in the data is written as
/// its id, so an aspect can name what it is about.
pub(crate) fn metadata(
    value: Value,
    depth: usize,
    handles: bool,
) -> anyhow::Result<serde_json::Value> {
    ensure!(
        depth < 64,
        "metadata is cyclic or exceeds 64 nesting levels"
    );
    if matches!(value.get_type(), "int" | "float") {
        let number = value.to_json_value()?;
        ensure!(number.is_number(), "metadata numbers must be finite");
        return Ok(number);
    }
    if value.is_none() || value.unpack_bool().is_some() || value.unpack_str().is_some() {
        return value.to_json_value();
    }
    if let Some(list) = ListRef::from_value(value) {
        return list
            .iter()
            .map(|v| metadata(v, depth + 1, handles))
            .collect::<anyhow::Result<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    if let Some(tuple) = TupleRef::from_value(value) {
        return tuple
            .iter()
            .map(|v| metadata(v, depth + 1, handles))
            .collect::<anyhow::Result<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    if handles {
        if let Some(net) = value.downcast_ref::<NetValue>() {
            return Ok(net.id.clone().into());
        }
        if let Some(port) = value.downcast_ref::<PortValue>() {
            return Ok(port.id.clone().into());
        }
        if let Some(component) = value.downcast_ref::<ComponentValue>() {
            return Ok(component.path.clone().into());
        }
        if let Some(module) = value.downcast_ref::<ModuleValue>() {
            return Ok(module.path.clone().into());
        }
        if let Some(group) = value.downcast_ref::<PortGroupValue>() {
            return Ok(group.ports.values().map(|port| port.id.clone()).collect());
        }
        if let Some(bundle) = value.downcast_ref::<BundleValue>() {
            return Ok(crate::interfaces::IoValue::Bundle(bundle.clone()).json());
        }
    }
    let mut result = serde_json::Map::new();
    if let Some(dict) = DictRef::from_value(value) {
        for (key, value) in dict.iter() {
            let key = key
                .unpack_str()
                .ok_or_else(|| anyhow!("metadata dictionary keys must be strings"))?;
            result.insert(key.into(), metadata(value, depth + 1, handles)?);
        }
    } else if let Some(fields) = StructRef::from_value(value) {
        for (key, value) in fields.iter() {
            result.insert(key.as_str().into(), metadata(value, depth + 1, handles)?);
        }
    } else {
        bail!("{} is not JSON data or a quantity", value.get_type());
    }
    Ok(serde_json::Value::Object(result))
}

/// A dictionary of JSON values under string keys.
pub(crate) fn record(
    value: Option<Value>,
    label: &str,
    handles: bool,
) -> anyhow::Result<Attributes> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(Attributes::new());
    };
    let dict = DictRef::from_value(value).ok_or_else(|| anyhow!("{label} must be a dictionary"))?;
    dict.iter()
        .map(|(key, value)| {
            let key = key
                .unpack_str()
                .ok_or_else(|| anyhow!("{label} keys must be strings"))?;
            let value = metadata(value, 0, handles)
                .with_context(|| format!("{label}.{key} must be JSON data or a quantity"))?;
            Ok((key.into(), value))
        })
        .collect()
}

fn quantity<'v>(value: Value<'v>, unit: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
    ensure!(
        matches!(value.get_type(), "int" | "float"),
        "{unit} expects a finite number"
    );
    ensure!(
        value.to_json_value()?.is_number(),
        "{unit} expects a finite number"
    );
    Ok(heap.alloc(AllocStruct([("value", value), ("unit", heap.alloc(unit))])))
}

fn strings(value: Value, label: &str) -> anyhow::Result<Vec<String>> {
    let list =
        ListRef::from_value(value).ok_or_else(|| anyhow!("{label} must be a list of pin names"))?;
    list.iter()
        .map(|item| {
            item.unpack_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow!("{label} must be a list of pin names"))
        })
        .collect()
}

/// A component's own nets: each a list of its pin names, or a record with
/// `ports` and a `name`. A bare list is named after its first pin.
fn own_nets(value: Option<Value>) -> anyhow::Result<Vec<OwnNet>> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(vec![]);
    };
    let list = ListRef::from_value(value).ok_or_else(|| {
        anyhow!("nets must be a list, each net a list of this component's pin names")
    })?;
    list.iter()
        .map(|net| {
            let Some(fields) = DictRef::from_value(net) else {
                return Ok(OwnNet {
                    name: None,
                    pins: strings(net, "a net")?,
                    when: None,
                });
            };
            let mut declared = OwnNet {
                name: None,
                pins: vec![],
                when: None,
            };
            for (key, value) in fields.iter() {
                match key.unpack_str() {
                    Some("ports") => declared.pins = strings(value, "a net's ports")?,
                    Some("name") => {
                        declared.name = Some(
                            value
                                .unpack_str()
                                .ok_or_else(|| anyhow!("a net's name must be a string"))?
                                .to_owned(),
                        )
                    }
                    // The state the net joins its ports in: a relay's
                    // contact, a valve's seat. pf-assemblies reads it.
                    Some("when") => {
                        declared.when = Some(
                            metadata(value, 0, false)
                                .context("a net's `when` must be JSON data")?,
                        )
                    }
                    _ => bail!(
                        "a net is a list of pin names, or a record with ports, a name and a `when`"
                    ),
                }
            }
            Ok(declared)
        })
        .collect()
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// The nets of one domain. `net("electrical")` is the type std calls
    /// `Net`: it declares an io, an interface field or a pin, and calling it
    /// makes a net. `net("electrical", "PE")` makes one directly, and
    /// `net("electrical", netclass = "dc24v")` is a type whose nets carry
    /// that class.
    fn net<'v>(
        domain: &str,
        name: Option<Value<'v>>,
        #[starlark(require = named)] netclass: Option<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let domain = Domain::try_from(domain)
            .map_err(|e| anyhow!("{}", e.message))?
            .as_str();
        // `class` is a Starlark keyword, so a sheet says `netclass`; the
        // record calls it `class`.
        let class = netclass;
        if let Some(class) = class {
            check_class(class)?;
        }
        Ok(match name.filter(|v| !v.is_none()) {
            Some(name) => {
                let net = self::net(domain, Some(name), eval)?;
                if let Some(class) = class {
                    classify(&net, class, eval)?;
                }
                eval.heap().alloc(net)
            }
            None => eval.heap().alloc(NetType {
                domain: domain.into(),
                class: class.map(str::to_owned),
            }),
        })
    }

    /// Mark a pin left open on purpose: `K3(supply3 = NotConnected())`. The
    /// pin still gets its own net; what changes is that nobody forgot it.
    fn NotConnected(domain: Option<Value>) -> anyhow::Result<NotConnectedValue> {
        let domain = domain
            .filter(|v| !v.is_none())
            .map(|value| {
                value
                    .downcast_ref::<NetType>()
                    .map(|ty| ty.domain.clone())
                    .ok_or_else(|| {
                        anyhow!("NotConnected takes a net type such as Net or Line, or nothing")
                    })
            })
            .transpose()?;
        Ok(NotConnectedValue { domain })
    }

    fn mm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mm", heap)
    }
    fn mm2<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mm2", heap)
    }
    fn awg<'v>(value: i32, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        ensure!(
            (0..=40).contains(&value),
            "awg expects an integer from 0 to 40"
        );
        quantity(heap.alloc(value), "AWG", heap)
    }
    fn bar<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "bar", heap)
    }
    fn DN<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "DN", heap)
    }

    /// One component: its pins and the net each sits on, its own nets, the
    /// library record it was made from, its attributes and its aspects.
    ///
    /// A pin is given a net or another component's port to join it; a net
    /// type (`Net`, `Line`) or `None` to get a fresh net of its own; or
    /// `NotConnected()` to say it is open on purpose. `nets` are the
    /// component's own: each a list of the pins it joins. `type` is a name,
    /// or a record with a `name` that is written once to the design's types.
    fn Component(
        name: &str,
        #[starlark(require = named)] pins: Option<Value>,
        #[starlark(require = named)] nets: Option<Value>,
        #[starlark(require = named)] r#type: Option<Value>,
        #[starlark(require = named)] attributes: Option<Value>,
        #[starlark(require = named)] aspects: Option<Value>,
        #[starlark(require = named)] pin_aliases: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<ComponentValue> {
        let attributes = record(attributes, "attributes", false)?;
        let aspects = record(aspects, "aspects", true)?;
        let mut pin_nets = BTreeMap::new();
        if let Some(pins) = pins.filter(|v| !v.is_none()) {
            let dict = DictRef::from_value(pins)
                .ok_or_else(|| anyhow!("pins must be a dictionary of pin name to net"))?;
            for (key, value) in dict.iter() {
                let key = key
                    .unpack_str()
                    .ok_or_else(|| anyhow!("pin names must be strings"))?;
                let on = if value.is_none() {
                    PinNet::Fresh {
                        domain: Domain::Electrical.as_str().into(),
                        class: None,
                        open: false,
                    }
                } else if let Some(ty) = value.downcast_ref::<NetType>() {
                    PinNet::Fresh {
                        domain: ty.domain.clone(),
                        class: ty.class.clone(),
                        open: false,
                    }
                } else if let Some(open) = value.downcast_ref::<NotConnectedValue>() {
                    PinNet::Fresh {
                        domain: open
                            .domain
                            .clone()
                            .unwrap_or_else(|| Domain::Electrical.as_str().into()),
                        class: None,
                        open: true,
                    }
                } else {
                    PinNet::On(net_value(value).map_err(|e| anyhow!("pin {key}: {e}"))?)
                };
                pin_nets.insert(key.to_owned(), on);
            }
        }
        let mut aliases = BTreeMap::new();
        if let Some(value) = pin_aliases.filter(|v| !v.is_none()) {
            let dict = DictRef::from_value(value)
                .ok_or_else(|| anyhow!("pin_aliases must be a dictionary"))?;
            for (alias, physical) in dict.iter() {
                let alias = alias
                    .unpack_str()
                    .ok_or_else(|| anyhow!("pin alias must be a string"))?;
                let physical = physical
                    .unpack_str()
                    .ok_or_else(|| anyhow!("pin alias target must be a string"))?;
                ensure!(
                    !alias.is_empty()
                        && alias.bytes().enumerate().all(|(i, c)| c == b'_'
                            || c.is_ascii_alphabetic()
                            || (i > 0 && c.is_ascii_digit())),
                    "invalid pin alias {alias:?}"
                );
                ensure!(
                    pin_nets.contains_key(physical),
                    "pin alias {alias} refers to unknown physical pin {physical}"
                );
                ensure!(
                    !pin_nets.contains_key(alias) || alias == physical,
                    "pin alias shadows physical pin {alias}"
                );
                if alias != physical {
                    aliases.insert(alias.to_owned(), physical.to_owned());
                }
            }
        }
        let nets = own_nets(nets)?;
        let store = store(eval)?;
        store.require_instance()?;
        let mut state = store.state.borrow_mut();
        let ty = match r#type.filter(|v| !v.is_none()) {
            None => None,
            Some(value) => Some(match value.unpack_str() {
                Some(name) => name.to_owned(),
                None => {
                    let mut record = self::record(Some(value), "type", false)
                        .context("type must be a name, or a record with a name")?;
                    let name = record
                        .remove("name")
                        .and_then(|name| name.as_str().map(str::to_owned))
                        .ok_or_else(|| anyhow!("a type record needs a name"))?;
                    let record = serde_json::Value::Object(record.into_iter().collect());
                    state.build.declare_type(&name, record)?;
                    name
                }
            }),
        };
        let built = state.build.component(ComponentSpec {
            name: name.to_owned(),
            pins: pin_nets,
            nets,
            ty,
            attributes,
            aspects,
        })?;
        Ok(ComponentValue {
            pins: built
                .ports
                .into_iter()
                .map(|(pin, (id, net))| {
                    let port = PortValue {
                        id,
                        component: built.path.clone(),
                        name: pin.clone(),
                        net,
                    };
                    (pin, port)
                })
                .collect(),
            path: built.path,
            pin_aliases: aliases,
        })
    }

    /// State an aspect of the module being evaluated: typed data under a
    /// name, owned by the library that reads it. The kernel stores it unread.
    /// A net, port, component or module in the value is written as its id.
    /// With `append`, the aspect is a list and the value joins it, which is
    /// how a module states several requirements.
    fn aspect<'v>(
        name: &str,
        value: Value<'v>,
        #[starlark(require = named, default = false)] append: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = store(eval)?;
        store.require_instance()?;
        check_aspect_name(name)?;
        let value = metadata(value, 0, true)
            .with_context(|| format!("aspect {name:?} must be JSON data"))?;
        // The statement in the sheet, not the std helper it went through.
        let stack = eval.call_stack();
        let site = (stack.frames.iter())
            .find_map(|frame| frame.location.as_ref())
            .map_or_else(|| location(eval), ToString::to_string);
        let mut state = store.state.borrow_mut();
        let path = state.build.current_mut().path.clone();
        state.aspect_sites.insert(format!("{path}: {name}"), site);
        let instance = state.build.current_mut();
        match (instance.aspects.get_mut(name), append) {
            (None, false) => {
                instance.aspects.insert(name.into(), value);
            }
            (None, true) => {
                instance
                    .aspects
                    .insert(name.into(), serde_json::json!([value]));
            }
            (Some(serde_json::Value::Array(items)), true) => items.push(value),
            (Some(_), true) => {
                bail!("{path} states {name:?} as one value; it cannot be appended to")
            }
            (Some(_), false) => bail!("{path} already states its {name:?} aspect"),
        }
        Ok(NoneType)
    }

    /// Stop the evaluation with `message` unless `condition` holds.
    fn check(condition: bool, message: &str, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        if !condition {
            return Err(EvalError::new(location(eval), message).into());
        }
        Ok(NoneType)
    }

    /// Stop the evaluation with `message`.
    fn error(message: &str, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        Err(EvalError::new(location(eval), message).into())
    }

    /// Report `message` and carry on: the design still builds.
    fn warn(message: &str, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        let store = store(eval)?;
        store.state.borrow_mut().diagnostics.push(Diagnostic {
            level: Level::Warning,
            at: location(eval),
            message: message.to_owned(),
        });
        Ok(NoneType)
    }
}
