// starlark_module emits wrappers for the public Component keyword signature.
#![allow(clippy::too_many_arguments)]

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, ensure, Context};
use pf_aspects::Domain;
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
    build::{check_aspect_name, ComponentSpec, ConnectionSpec, Given, OwnNet, PortNet},
    interfaces::BundleValue,
    modules::ModuleValue,
    values::{
        ComponentValue, ConnectionValue, NetType, NetValue, NotConnectedValue, ParameterValue,
        PortGroupValue, PortValue,
    },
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
    // A parameter over several ports stands for the one net they are on.
    if let Some(parameter) = value.downcast_ref::<ParameterValue>() {
        if let Some(port) = parameter.ports.first() {
            return Ok(port.net.clone());
        }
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
/// With `handles`, a net, port, component, connection or module in the data
/// is written as its id, so an aspect can name what it is about.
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
        if let Some(connection) = value.downcast_ref::<ConnectionValue>() {
            return Ok(connection.id.clone().into());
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
    let list = ListRef::from_value(value)
        .ok_or_else(|| anyhow!("{label} must be a list of port names"))?;
    list.iter()
        .map(|item| {
            item.unpack_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow!("{label} must be a list of port names"))
        })
        .collect()
}

/// A component's own nets: each a list of its port names, or a record with
/// `ports` and a `name`. A bare list is named after its first port.
fn own_nets(value: Option<Value>) -> anyhow::Result<Vec<OwnNet>> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(vec![]);
    };
    let list = ListRef::from_value(value).ok_or_else(|| {
        anyhow!("nets must be a list, each net a list of this component's port names")
    })?;
    list.iter()
        .map(|net| {
            let Some(fields) = DictRef::from_value(net) else {
                return Ok(OwnNet {
                    name: None,
                    pins: strings(net, "a net")?,
                });
            };
            let mut declared = OwnNet {
                name: None,
                pins: vec![],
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
                    _ => bail!("a net is a list of port names, or a record with ports and a name"),
                }
            }
            Ok(declared)
        })
        .collect()
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// The nets of one domain, as a type and as a constructor.
    ///
    /// `net("electrical")` is the type std calls `Net` and `net("fluidic")`
    /// the one it calls `Line`: it declares an io, an interface field or a
    /// port, and calling it makes a net. A net assigned to a top-level
    /// variable takes its name; one made inside a function or a loop is
    /// given a name. A list of parts, `Net(["X1.N5", "1"])`, is joined with
    /// dots, and a dot written inside a part is escaped so names never
    /// collide. A net keeps the first class stated for it.
    ///
    /// # Arguments
    ///
    /// * `domain`: `"electrical"` or `"fluidic"`.
    /// * `name`: makes one net with this name instead of returning the type.
    /// * `netclass`: what the type's nets carry, one word such as `"dc24v"`;
    ///   `class` is a Starlark keyword.
    ///
    /// Examples:
    ///
    /// ```python
    /// Dc24 = net("electrical", netclass = "dc24v")
    /// supply = Dc24()
    /// pe = net("electrical", "PE")
    /// ```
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

    /// Mark a port left open on purpose.
    ///
    /// The port still gets a net of its own; what changes is that nobody
    /// forgot it, which is recorded under `pf.not_connected`.
    ///
    /// # Arguments
    ///
    /// * `domain`: the net type of a port that is not electrical, `Line`.
    ///
    /// Examples:
    ///
    /// ```python
    /// K3 = EL2008("K3", supply3 = NotConnected())
    /// ```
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

    /// A length in millimetres.
    ///
    /// A quantity is an immutable value with `value` and `unit` fields,
    /// written to the design as `{"value": 2500, "unit": "mm"}`. Quantities
    /// compare equal and read their fields; they are never converted.
    ///
    /// # Arguments
    ///
    /// * `value`: the number of millimetres.
    ///
    /// Examples:
    ///
    /// ```python
    /// Wire("W1", a = x.b, b = load, length = mm(250))
    /// ```
    fn mm<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mm", heap)
    }
    /// A cross-section in square millimetres, a quantity like `mm`.
    ///
    /// # Arguments
    ///
    /// * `value`: the number of square millimetres.
    ///
    /// Examples:
    ///
    /// ```python
    /// Core("RD", mm2(0.75))
    /// ```
    fn mm2<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "mm2", heap)
    }
    /// A wire gauge in AWG, a quantity like `mm`. It is recorded as AWG and
    /// never converted to square millimetres.
    ///
    /// # Arguments
    ///
    /// * `value`: an integer gauge from 0 to 40.
    ///
    /// Examples:
    ///
    /// ```python
    /// Core("WHBU", awg(24))
    /// ```
    fn awg<'v>(value: i32, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        ensure!(
            (0..=40).contains(&value),
            "awg expects an integer from 0 to 40"
        );
        quantity(heap.alloc(value), "AWG", heap)
    }
    /// A pressure in bar, a quantity like `mm`.
    ///
    /// # Arguments
    ///
    /// * `value`: the number of bar.
    ///
    /// Examples:
    ///
    /// ```python
    /// GasSupply("GN2", port = supply, pressure = bar(200))
    /// ```
    fn bar<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "bar", heap)
    }
    /// A nominal pipe size, a quantity like `mm`.
    ///
    /// # Arguments
    ///
    /// * `value`: the nominal diameter.
    ///
    /// Examples:
    ///
    /// ```python
    /// Tube("T1", a = supply, b = valve.a, size = DN(10))
    /// ```
    fn DN<'v>(value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        quantity(value, "DN", heap)
    }

    /// One component: its ports and the net each sits on, its own nets, the
    /// library record it was made from, its attributes and its aspects.
    ///
    /// A sheet normally makes components through a library type
    /// (`ComponentType`); this is the primitive under it. The returned value
    /// gives each port, `x.p` or `x["1"]`, with `.net`, `.domain`, `.name`
    /// and `.component`. A port is accepted wherever a net is, so giving a
    /// port another component's port joins it to that port's net. Two ports
    /// compare equal only when they are the same port. Ports sharing a
    /// dotted prefix form a group: `x.face` holds `face.1`, `face.2`, …
    /// keyed by what follows the dot.
    ///
    /// Attributes and aspects are captured as JSON when the call is made:
    /// string keys, finite numbers, quantities, nested no deeper than 64.
    /// A conductor is not a component: it is a `Connection`.
    ///
    /// # Arguments
    ///
    /// * `name`: the component's name in its module, its path's last part.
    /// * `ports`: port name to what it is on: a net or a port to join it, a
    ///   net type (`Net`, `Line`) or `None` for a fresh net of its own, or
    ///   `NotConnected()` for one left open on purpose.
    /// * `nets`: the component's own junctions, each a list of two or more
    ///   ports it joins, or a record `{"name": ..., "ports": [...]}`.
    /// * `type`: the library type's name, or a record with a `name` that is
    ///   written once to the design's `types`.
    /// * `attributes`: the instance's values, one flat map.
    /// * `aspects`: typed data by aspect name, such as `part`.
    /// * `parameters`: a name a sheet reaches a port by, where the port's
    ///   own name is not an identifier; it reaches nothing in the design.
    ///
    /// Examples:
    ///
    /// ```python
    /// x1 = Component("X1", ports = {"1": supply, "2": Net},
    ///     nets = [["1", "2"]], type = "demo.Terminal")
    /// ```
    fn Component(
        name: &str,
        #[starlark(require = named)] ports: Option<Value>,
        #[starlark(require = named)] nets: Option<Value>,
        #[starlark(require = named)] r#type: Option<Value>,
        #[starlark(require = named)] attributes: Option<Value>,
        #[starlark(require = named)] aspects: Option<Value>,
        #[starlark(require = named)] parameters: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<ComponentValue> {
        let attributes = record(attributes, "attributes", false)?;
        let aspects = record(aspects, "aspects", true)?;
        let mut port_nets = BTreeMap::new();
        if let Some(ports) = ports.filter(|v| !v.is_none()) {
            let dict = DictRef::from_value(ports)
                .ok_or_else(|| anyhow!("ports must be a dictionary of port name to net"))?;
            for (key, value) in dict.iter() {
                let key = key
                    .unpack_str()
                    .ok_or_else(|| anyhow!("port names must be strings"))?;
                let on = if value.is_none() {
                    PortNet::Fresh {
                        domain: Domain::Electrical.as_str().into(),
                        class: None,
                        open: false,
                    }
                } else if let Some(ty) = value.downcast_ref::<NetType>() {
                    PortNet::Fresh {
                        domain: ty.domain.clone(),
                        class: ty.class.clone(),
                        open: false,
                    }
                } else if let Some(open) = value.downcast_ref::<NotConnectedValue>() {
                    PortNet::Fresh {
                        domain: open
                            .domain
                            .clone()
                            .unwrap_or_else(|| Domain::Electrical.as_str().into()),
                        class: None,
                        open: true,
                    }
                } else {
                    PortNet::On(net_value(value).map_err(|e| anyhow!("port {key}: {e}"))?)
                };
                port_nets.insert(key.to_owned(), on);
            }
        }
        let mut aliases = BTreeMap::new();
        if let Some(value) = parameters.filter(|v| !v.is_none()) {
            let dict = DictRef::from_value(value)
                .ok_or_else(|| anyhow!("parameters must be a dictionary"))?;
            for (alias, physical) in dict.iter() {
                let alias = alias
                    .unpack_str()
                    .ok_or_else(|| anyhow!("a parameter must be a string"))?;
                // A port by its name, or several ports one net goes on.
                let markings: Vec<String> = match physical.unpack_str() {
                    Some(one) => vec![one.to_owned()],
                    None => strings(physical, "a parameter over several ports")
                        .context("a parameter names a port by a string, or several by a list")?,
                };
                ensure!(
                    !alias.is_empty()
                        && alias.bytes().enumerate().all(|(i, c)| c == b'_'
                            || c.is_ascii_alphabetic()
                            || (i > 0 && c.is_ascii_digit())),
                    "invalid parameter {alias:?}"
                );
                for marking in &markings {
                    ensure!(
                        port_nets.contains_key(marking),
                        "parameter {alias} refers to unknown port {marking}"
                    );
                }
                ensure!(
                    !port_nets.contains_key(alias) || markings == [alias],
                    "parameter shadows port {alias}"
                );
                if markings != [alias] {
                    aliases.insert(alias.to_owned(), markings);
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
            pins: port_nets,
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
            parameters: aliases,
        })
    }

    /// One built span of a net, between two ends: a conductor, a pipe, or
    /// two ports that touch.
    ///
    /// A sheet normally states one through a library type (`ConductorType`,
    /// `CableType`); this is the primitive under them. Each end is a port, a
    /// net or `None`. A port is that end. A net lands on the one port of that
    /// net inside this module other than the other end, or, with none inside,
    /// on this module's io field that names it, a flying lead. `None` is a
    /// free end, landing nowhere; one end may be. A port nobody gave a net
    /// joins the other end's net, two such ports make a net named after the
    /// connection, and two different nets a sheet stated are an error: a
    /// connection builds one net.
    ///
    /// # Arguments
    ///
    /// * `name`: its name in this module; a composed name is a list of parts.
    /// * `a`: one end: a port, a net, or `None`.
    /// * `b`: the other end.
    /// * `by`: what builds it: `conductor`, `pipe` or `mate`.
    /// * `designator`: what is printed on it, when that is not its name.
    /// * `type`: the library type's name, or a record with a `name`.
    /// * `cable`: the component it is one of several in.
    /// * `attributes`: its values, one flat map.
    /// * `aspects`: typed data by aspect name, such as `part`.
    ///
    /// Examples:
    ///
    /// ```python
    /// Connection("W1", a = x1.p1, b = k1.a1, by = "conductor",
    ///     attributes = {"colour": "RD", "gauge": mm2(0.75)})
    /// ```
    fn Connection<'v>(
        name: Value<'v>,
        #[starlark(require = named)] a: Value<'v>,
        #[starlark(require = named)] b: Value<'v>,
        #[starlark(require = named)] by: &str,
        #[starlark(require = named)] designator: Option<&str>,
        #[starlark(require = named)] r#type: Option<Value<'v>>,
        #[starlark(require = named)] cable: Option<Value<'v>>,
        #[starlark(require = named)] attributes: Option<Value<'v>>,
        #[starlark(require = named)] aspects: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<ConnectionValue> {
        let name = match name.unpack_str() {
            Some(text) => text.to_owned(),
            None => ListRef::from_value(name)
                .ok_or_else(|| anyhow!("a connection's name is a string or a list of name parts"))?
                .iter()
                .map(|part| {
                    part.unpack_str()
                        .map(pf_ir::escape)
                        .ok_or_else(|| anyhow!("name parts must be strings"))
                })
                .collect::<anyhow::Result<Vec<_>>>()?
                .join("."),
        };
        ensure!(
            !by.trim().is_empty(),
            "{name}: by says what builds it, such as {}",
            pf_aspects::words(pf_aspects::Domain::Electrical.as_str()).built()
        );
        let given = |value: Value<'v>, end: &str| -> anyhow::Result<Given> {
            if value.is_none() {
                return Ok(Given::Free);
            }
            if let Some(port) = value.downcast_ref::<PortValue>() {
                return Ok(Given::Port(port.id.clone()));
            }
            if let Some(parameter) = value.downcast_ref::<ParameterValue>() {
                return Ok(Given::OneOf(
                    parameter.ports.iter().map(|port| port.id.clone()).collect(),
                ));
            }
            if let Some(net) = value.downcast_ref::<NetValue>() {
                return Ok(Given::Net(net.id.clone()));
            }
            bail!(
                "{name}: end {end} takes a port, a net or None; got {}",
                value.get_type()
            )
        };
        let (a, b) = (given(a, "a")?, given(b, "b")?);
        let cable = match cable.filter(|v| !v.is_none()) {
            None => None,
            Some(value) => Some(
                value
                    .downcast_ref::<ComponentValue>()
                    .map(|c| c.path.clone())
                    .ok_or_else(|| {
                        anyhow!("{name}: cable takes the component it is one of several in")
                    })?,
            ),
        };
        let attributes = record(attributes, "attributes", false)?;
        let aspects = record(aspects, "aspects", true)?;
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
        let (id, net) = state.build.connection(ConnectionSpec {
            name,
            a,
            b,
            by: by.to_owned(),
            designator: designator.map(str::to_owned),
            ty,
            cable,
            attributes,
            aspects,
        })?;
        let domain = (state.build.design.nets.iter())
            .find(|n| n.id == net)
            .map(|n| n.domain.clone())
            .unwrap_or_default();
        Ok(ConnectionValue {
            id,
            net: NetValue { id: net, domain },
        })
    }

    /// State an aspect of the module being evaluated: typed data under a
    /// name, owned by the library that reads it. The kernel stores it unread.
    ///
    /// A net, port, component or module in the value is written as its id.
    /// An aspect its owner refuses once the design exists is reported on the
    /// line that stated it.
    ///
    /// # Arguments
    ///
    /// * `name`: a known aspect name, or `library.name` for a library's own.
    /// * `value`: the data, JSON with ids in place of design values.
    /// * `append`: the aspect is a list and the value joins it, which is how
    ///   a module states several requirements.
    ///
    /// Examples:
    ///
    /// ```python
    /// aspect("acme.cooling", {"fans": 2})
    /// ```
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

    /// Stop the evaluation with `message` unless `condition` holds. The error
    /// points at the line that called it.
    ///
    /// # Arguments
    ///
    /// * `condition`: what has to hold.
    /// * `message`: what to say when it does not.
    ///
    /// Examples:
    ///
    /// ```python
    /// check(n_terminals >= 8, "X1 needs eight terminals")
    /// ```
    fn check(condition: bool, message: &str, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        if !condition {
            return Err(EvalError::new(location(eval), message).into());
        }
        Ok(NoneType)
    }

    /// Stop the evaluation with `message`, at the line that called it.
    ///
    /// # Arguments
    ///
    /// * `message`: what went wrong.
    ///
    /// Examples:
    ///
    /// ```python
    /// if channel not in [2, 3]:
    ///     error("the vent is on channel 2 or 3")
    /// ```
    fn error(message: &str, eval: &mut Evaluator) -> anyhow::Result<NoneType> {
        Err(EvalError::new(location(eval), message).into())
    }

    /// The standard library's table of words, by domain: what each domain
    /// calls a port, a net and what builds a connection (`std/domains.json`).
    /// std reads it through `@pf/domains.star`; a sheet never needs it.
    ///
    /// Examples:
    ///
    /// ```python
    /// domain_words()["electrical"]["port"]  # "pin"
    /// ```
    fn domain_words<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let table: serde_json::Value = serde_json::from_str(pf_aspects::table_json())?;
        Ok(crate::interfaces::alloc_json(&table, heap, false))
    }

    /// Report `message` and carry on: the design still builds, and the
    /// warning is carried to the viewer with the line that raised it.
    ///
    /// # Arguments
    ///
    /// * `message`: what to report.
    ///
    /// Examples:
    ///
    /// ```python
    /// warn("no enclosure selected yet")
    /// ```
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
