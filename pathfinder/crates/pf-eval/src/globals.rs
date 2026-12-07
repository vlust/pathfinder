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
        dict::DictRef, list::ListRef, none::NoneType, structs::StructRef, tuple::TupleRef, Heap,
        Value, ValueLike,
    },
};

use crate::{
    absolute,
    build::{check_aspect_name, ComponentSpec, ConductorSpec, EndAt, Item, OwnNet, PortNet, To},
    interfaces::BundleValue,
    modules::ModuleValue,
    terminations::{TerminationType, TerminationValue},
    values::{
        CableValue, ComponentValue, ConductorValue, EndValue, NetType, NetValue, NotConnectedValue,
        ParameterValue, PortGroupValue, PortValue,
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
    store.schematic_only(|schematic| {
        format!("a net is made in the schematic, {schematic}: a layout sheet connects nothing")
    })?;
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

/// The sheet line a statement is on, not the std helper it went through:
/// the outermost frame of the module being evaluated.
pub(crate) fn sheet_line(eval: &Evaluator) -> String {
    let stack = eval.call_stack();
    (stack.frames.iter())
        .find_map(|frame| frame.location.as_ref())
        .map_or_else(|| location(eval), ToString::to_string)
}

/// The lines of the sheet a statement is written on, as `sheet_line` finds
/// them: the outermost frame of the module being evaluated.
pub(crate) fn sheet_lines(eval: &Evaluator) -> Option<crate::Written> {
    let stack = eval.call_stack();
    let span = (stack.frames.iter())
        .find_map(|frame| frame.location.clone())
        .or_else(|| eval.call_stack_top_location())?;
    let lines = span.resolve_span();
    Some(crate::Written {
        file: absolute(std::path::Path::new(span.filename())),
        from: lines.begin.line as u32 + 1,
        to: lines.end.line as u32 + 1,
    })
}

/// The file a call was written in, and the line: the innermost frame of the
/// call stack outside the standard library, so a std helper that takes a
/// path on behalf of its caller resolves it where the caller wrote it.
pub(crate) fn stated_in(store: &Store, eval: &Evaluator) -> (std::path::PathBuf, String) {
    let std_root = canonical(&store.roots.std_root);
    let outside = |file: &str| !canonical(std::path::Path::new(file)).starts_with(&std_root);
    let stack = eval.call_stack();
    let found = (stack.frames.iter().rev())
        .filter_map(|frame| frame.location.as_ref())
        .chain(eval.call_stack_top_location().as_ref())
        .find(|span| outside(span.filename()))
        .map(|span| {
            (
                absolute(std::path::Path::new(span.filename())),
                span.to_string(),
            )
        });
    found.unwrap_or_else(|| {
        let context = store.contexts.borrow();
        let path = context.last().expect("active evaluation").path.clone();
        (path, location(eval))
    })
}

fn canonical(path: &std::path::Path) -> std::path::PathBuf {
    absolute(path)
        .canonicalize()
        .unwrap_or_else(|_| absolute(path))
}

/// One value passed where a net is wanted, as what it carries: a net (a
/// port stands for its), a conductor, a cable's conductor end, or a
/// termination. None for a value that is none of these.
pub(crate) fn item(value: Value) -> Option<Item> {
    if let Some(conductor) = value.downcast_ref::<ConductorValue>() {
        return Some(Item::Conductor(conductor.id.clone()));
    }
    if let Some(end) = value.downcast_ref::<EndValue>() {
        return Some(Item::End(end.id.clone(), end.end));
    }
    if let Some(termination) = value.downcast_ref::<TerminationValue>() {
        return Some(Item::Termination(Box::new(termination.applied.clone())));
    }
    net_value(value).ok().map(|net| Item::Net(net.id))
}

/// A value passed into a port: one value, which is one net. A list is
/// refused: a port takes one value, and two ends reach one port only as one
/// termination over both. None for a value that is no net at all.
pub(crate) fn items(value: Value, what: &str) -> anyhow::Result<Option<Vec<Item>>> {
    ensure!(
        ListRef::from_value(value).is_none() && TupleRef::from_value(value).is_none(),
        "{what} is given a list; a port takes one value, and two ends reach one port only as one termination over both"
    );
    Ok(item(value).map(|item| vec![item]))
}

/// A value that carries a conductor's end somewhere: a conductor, an end, or
/// a termination on ends. None for anything else, a plain net included.
pub(crate) fn leads(value: Value) -> Option<Vec<Item>> {
    item(value).filter(Item::leads).map(|item| vec![item])
}

/// Refuse a list that holds a conductor's end: each parameter takes one
/// value.
pub(crate) fn no_list_of_ends(value: Value, what: &str) -> anyhow::Result<()> {
    if let Some(list) = ListRef::from_value(value) {
        ensure!(
            !list.iter().any(|v| leads(v).is_some()),
            "{what} is given a list of ends; it takes one value"
        );
    }
    Ok(())
}

/// Pass `items` on as one net to `child`, a module being made: the net
/// they are, with each end handed on to land on the one port of that net
/// inside the child.
pub(crate) fn hand_on(
    items: &[Item],
    what: &str,
    child: &str,
    eval: &Evaluator,
) -> anyhow::Result<NetValue> {
    let store = store(eval)?;
    store.require_instance()?;
    let at = sheet_line(eval);
    let mut state = store.state.borrow_mut();
    let net = state.build.unite_items(items, what)?;
    state
        .build
        .place(items, &To::Net(net.id.clone(), child.to_owned()), &at)?;
    Ok(net)
}

/// The ports a layout sheet names where an end lands: a port, or the ports
/// of a parameter one net goes on. None for anything else.
pub(crate) fn ports_of(value: Value) -> anyhow::Result<Option<Vec<String>>> {
    crate::layout::unreached(value)?;
    if let Some(port) = value.downcast_ref::<PortValue>() {
        return Ok(Some(vec![port.id.clone()]));
    }
    if let Some(parameter) = value.downcast_ref::<ParameterValue>() {
        return Ok(Some(parameter.ports.iter().map(|p| p.id.clone()).collect()));
    }
    Ok(None)
}

/// One end of a conductor a layout sheet states: a port, a parameter's
/// ports, or a termination stated on one.
fn end_at(value: Value, shown: &str, end: &str) -> anyhow::Result<EndAt> {
    if let Some(termination) = value.downcast_ref::<TerminationValue>() {
        ensure!(
            !termination.at.is_empty(),
            "{shown} end {end}: {} is stated on no port",
            termination.applied.name
        );
        return Ok(EndAt {
            ports: termination.at.clone(),
            termination: Some(termination.applied.clone()),
        });
    }
    match ports_of(value)? {
        Some(ports) => Ok(EndAt {
            ports,
            termination: None,
        }),
        None => bail!(
            "{shown} end {end} lands on a port, x1.p1, or a termination stated on one, FERRULE_05(x1.p1); got {}",
            value.get_type()
        ),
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
    crate::layout::unreached(value)?;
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
        if let Some(conductor) = value.downcast_ref::<ConductorValue>() {
            return Ok(conductor.id.clone().into());
        }
        if let Some(end) = value.downcast_ref::<EndValue>() {
            return Ok(format!("{}#{}", end.id, end.side()).into());
        }
        if let Some(cable) = value.downcast_ref::<CableValue>() {
            return Ok(cable.path.clone().into());
        }
        // A cable's side, where a harness section ends: the cable and the
        // side, `plant/H/W1#b`.
        if let Some(side) = value.downcast_ref::<crate::values::CableSideValue>() {
            return Ok(format!("{}#{}", side.path, if side.end == 0 { "a" } else { "b" }).into());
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

/// The cable a connection is one conductor of: its component, or its name
/// in the module being evaluated.
fn cable_path(
    cable: Option<Value>,
    name: &str,
    eval: &Evaluator,
) -> anyhow::Result<Option<String>> {
    let Some(value) = cable.filter(|v| !v.is_none()) else {
        return Ok(None);
    };
    if let Some(component) = value.downcast_ref::<ComponentValue>() {
        return Ok(Some(component.path.clone()));
    }
    let cable = value.unpack_str().ok_or_else(|| {
        anyhow!("{name}: cable takes the cable it is one of several in, or its name")
    })?;
    let store = store(eval)?;
    let here = store.state.borrow().build.current().path.clone();
    Ok(Some(format!("{here}/{cable}")))
}

/// A type given as a name, or as a record with a name, which is declared.
fn type_name(
    value: Option<Value>,
    build: &mut crate::build::Build,
) -> anyhow::Result<Option<String>> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(None);
    };
    if let Some(name) = value.unpack_str() {
        return Ok(Some(name.to_owned()));
    }
    let mut record = record(Some(value), "type", false)
        .context("type must be a name, or a record with a name")?;
    let name = record
        .remove("name")
        .and_then(|name| name.as_str().map(str::to_owned))
        .ok_or_else(|| anyhow!("a type record needs a name"))?;
    build.declare_type(
        &name,
        serde_json::Value::Object(record.into_iter().collect()),
    )?;
    Ok(Some(name))
}

/// A connection's name: a string, or the parts of a composed one.
fn connection_name(name: Value) -> anyhow::Result<String> {
    if let Some(text) = name.unpack_str() {
        return Ok(text.to_owned());
    }
    Ok(ListRef::from_value(name)
        .ok_or_else(|| anyhow!("a connection's name is a string or a list of name parts"))?
        .iter()
        .map(|part| {
            part.unpack_str()
                .map(pf_ir::escape)
                .ok_or_else(|| anyhow!("name parts must be strings"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?
        .join("."))
}

/// `Connection`: a conductor a schematic passes where it goes, or one a
/// layout sheet states between the ports its ends name.
fn state_conductor<'v>(
    name: Value<'v>,
    net: Option<Value<'v>>,
    ends: [Option<Value<'v>>; 2],
    by: &str,
    domain: Option<Value<'v>>,
    designator: Option<&str>,
    ty: Option<Value<'v>>,
    cable: Option<Value<'v>>,
    attributes: Option<Value<'v>>,
    aspects: Option<Value<'v>>,
    eval: &mut Evaluator<'v, '_, '_>,
) -> anyhow::Result<Value<'v>> {
    let name = connection_name(name)?;
    let shown = designator.unwrap_or(&name).to_owned();
    ensure!(
        !by.trim().is_empty(),
        "{shown}: by says what builds it, such as {}",
        pf_aspects::words(Domain::Electrical.as_str()).built()
    );
    let net = match net.filter(|v| !v.is_none()) {
        None => None,
        Some(value) => Some(net_value(value).map_err(|_| {
            anyhow!(
                "{shown} is a span of a net; it is given {}",
                value.get_type()
            )
        })?),
    };
    let domain = match (domain.filter(|v| !v.is_none()), &net) {
        (_, Some(net)) => net.domain.clone(),
        (Some(value), None) => value
            .downcast_ref::<NetType>()
            .map(|ty| ty.domain.clone())
            .ok_or_else(|| anyhow!("{shown}: domain is a net type, Net or Line"))?,
        (None, None) => Domain::Electrical.as_str().into(),
    };
    let cable = cable_path(cable, &name, eval)?;
    let attributes = record(attributes, "attributes", false)?;
    let aspects = record(aspects, "aspects", true)?;
    let store = store(eval)?;
    store.require_instance()?;
    let at = sheet_line(eval);
    let reading = store.reading_layout();
    let ends = ends.map(|end| end.filter(|v| !v.is_none()));
    let named = ends.iter().any(Option::is_some);
    if named && reading.is_none() {
        let layout = (store.contexts.borrow().last())
            .and_then(|c| crate::layout::layout_sheet_of(&c.path))
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "its layout sheet".into());
        bail!("{shown} names the ports it joins, which a conductor does in a layout sheet, {layout}; in a schematic it is passed into ports");
    }
    if let (Some(reading), Some(_)) = (&reading, &net) {
        bail!(
            "{shown} is given a net: in a layout sheet a conductor names the two ports it joins, which are on a net of {} already",
            reading.schematic
        );
    }
    let ends = [("a", ends[0]), ("b", ends[1])]
        .map(|(side, end)| end.map(|v| end_at(v, &shown, side)).transpose());
    let [a, b] = ends;
    let ends = [a?, b?];
    let mut state = store.state.borrow_mut();
    let ty = type_name(ty, &mut state.build)?;
    let spec = ConductorSpec {
        name,
        net: net.map(|n| n.id),
        domain: domain.clone(),
        by: by.to_owned(),
        designator: designator.map(str::to_owned),
        ty,
        cable,
        attributes,
        aspects,
    };
    let (id, shown) = if reading.is_some() {
        state.build.state_between(spec, ends, &at)?
    } else {
        state.build.state(spec, &at)?
    };
    Ok(eval.heap().alloc(ConductorValue { id, shown, domain }))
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
    /// * `domain`: a net type of the domain, `Net` or `Line`, as a sheet
    ///   writes it; std's prelude, which defines those two, names the domain,
    ///   `"electrical"` or `"fluidic"`.
    /// * `name`: makes one net with this name instead of returning the type.
    /// * `netclass`: what the type's nets carry, one word such as `"dc24v"`;
    ///   `class` is a Starlark keyword.
    ///
    /// Examples:
    ///
    /// ```python
    /// Dc24 = net(Net, netclass = "dc24v")
    /// supply = Dc24()
    /// pe = net(Net, "PE")
    /// ```
    fn net<'v>(
        domain: Value<'v>,
        name: Option<Value<'v>>,
        #[starlark(require = named)] netclass: Option<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let domain = match (domain.downcast_ref::<NetType>(), domain.unpack_str()) {
            (Some(ty), _) => ty.domain.clone(),
            (None, Some(word)) => word.to_owned(),
            _ => bail!(
                "net takes the net type of its domain, Net or Line; got {}",
                domain.get_type()
            ),
        };
        let domain = Domain::try_from(domain.as_str())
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

    /// Mark a port, or a conductor's end, left open on purpose.
    ///
    /// Given for a port, the port still gets a net of its own; what changes
    /// is that nobody forgot it, which is recorded under `pf.not_connected`.
    /// Given a conductor's end, `NotConnected(w1.bS)`, that end is free on
    /// purpose, a screen cut back: the connection records it under
    /// `pf.not_connected`, and the open check does not report it. An end
    /// that is free and not marked is still reported.
    ///
    /// # Arguments
    ///
    /// * `what`: the net type of a port that is not electrical, `Line`; or
    ///   the conductor's end left open, or a conductor, whose next free end
    ///   it is.
    ///
    /// Examples:
    ///
    /// ```python
    /// K3 = EL2008("K3", supply3 = NotConnected())
    /// NotConnected(w1.bS)
    /// ```
    fn NotConnected<'v>(
        what: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let what = what.filter(|v| !v.is_none());
        if let Some(Item::Conductor(id) | Item::End(id, _)) = what.and_then(item) {
            let end = what.and_then(|v| v.downcast_ref::<EndValue>().map(|e| e.end));
            let store = store(eval)?;
            store.require_instance()?;
            let at = sheet_line(eval);
            store.state.borrow_mut().build.leave_open(&id, end, &at)?;
            return Ok(Value::new_none());
        }
        let domain = what
            .map(|value| {
                value
                    .downcast_ref::<NetType>()
                    .map(|ty| ty.domain.clone())
                    .ok_or_else(|| {
                        anyhow!("NotConnected takes a net type such as Net or Line, a conductor's end, or nothing")
                    })
            })
            .transpose()?;
        Ok(eval.heap().alloc(NotConnectedValue { domain }))
    }

    /// A file of the project or of a library, named as `load()` names one
    /// and checked to exist where it is stated.
    ///
    /// The path is read from the file that states it: the sheet or library
    /// whose line calls `File`, or calls the std helper that does, such as
    /// `Footprint`. The value is the name the file has from anywhere, and
    /// never a path on one machine: `@hardware/footprints/x.kicad_mod` in a
    /// library, `//boards/footprints/x.kicad_mod` from the root sheet's
    /// directory, so it can be written into `design.json` and read back by
    /// a tool that resolves it as `load()` would.
    ///
    /// # Arguments
    ///
    /// * `path`: the file: relative to the file that states it, `//...` from
    ///   the root sheet's directory, or `@library/...`.
    ///
    /// Examples:
    ///
    /// ```python
    /// soic8 = File("footprints/SOIC-8.kicad_mod")
    /// ```
    fn File(path: &str, eval: &mut Evaluator) -> anyhow::Result<String> {
        let store = store(eval)?;
        let (origin, at) = stated_in(store, eval);
        store
            .roots
            .name_file(path, &origin)
            .map_err(|e| EvalError::new(at, e.to_string()).into())
    }

    /// A KiCad symbol read from its file into a drawing, as `symbol(...)` of
    /// `@pf/drawing.star` takes one; `KicadSymbol` of `@pf/board.star` is what
    /// a library calls.
    ///
    /// The file is named as `File` names one. The result has the drawing's
    /// `id`, `width`, `height`, `draw`, `anchors` (each pin's number to where
    /// it ends), `text` (each pin's name and number where KiCad draws them,
    /// and the body's text), `doc` from the symbol's description, and
    /// `kicad`, the file's name and the symbol's. What the importer cannot
    /// draw stops the build at the line that names the file, with the line
    /// of the symbol file it is on.
    ///
    /// # Arguments
    ///
    /// * `file`: the `.kicad_sym` file: relative to the file that states
    ///   it, `//...` from the root sheet's directory, or `@library/...`.
    /// * `name`: the symbol in the file, where it holds more than one.
    ///
    /// Examples:
    ///
    /// ```python
    /// read = kicad_symbol("symbols/THVD1450D.kicad_sym")
    /// ```
    fn kicad_symbol<'v>(
        file: &str,
        #[starlark(require = named, default = NoneType)] name: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = store(eval)?;
        let (origin, at) = stated_in(store, eval);
        let fail =
            |message: String| -> anyhow::Error { EvalError::new(at.clone(), message).into() };
        if !file.ends_with(".kicad_sym") {
            return Err(fail(format!(
                "a KiCad symbol is a .kicad_sym file; got {file:?}"
            )));
        }
        let name = match name.unpack_str() {
            Some(name) => Some(name),
            None if name.is_none() => None,
            None => return Err(fail("a symbol's name is a string".into())),
        };
        let named = (store.roots.name_file(file, &origin)).map_err(|e| fail(e.to_string()))?;
        let path = (store.roots.resolve(file, &origin)).map_err(|e| fail(e.to_string()))?;
        let symbol = crate::kicad::read(&path, name).map_err(|e| fail(format!("{named}: {e}")))?;
        Ok(crate::interfaces::alloc_json(
            &symbol.json(&named),
            eval.heap(),
            false,
        ))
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
    ///   conductor, a conductor's end or a termination, a net type (`Net`,
    ///   `Line`) or `None` for a fresh net of its own, or `NotConnected()`
    ///   for one left open on purpose. A port takes one value; a list is
    ///   refused.
    /// * `nets`: the component's own junctions, each a list of two or more
    ///   ports it joins, or a record `{"name": ..., "ports": [...]}`.
    /// * `type`: the library type's name, or a record with a `name` that is
    ///   written once to the design's `types`.
    /// * `attributes`: the instance's values, one flat map.
    /// * `aspects`: typed data by aspect name, such as `part`.
    /// * `parameters`: a name a sheet reaches a port by, where the port's
    ///   own name is not an identifier; it reaches nothing in the design.
    /// * `conductors`: for a cable, a part with no ports: each of its
    ///   conductors by id. The value returned then gives their ends by side,
    ///   `w.a1` and `w.b1` for conductor 1, as a sheet passes them, and its
    ///   sides `w.a` and `w.b`, which give an end by the id, `w.a["1"]`.
    ///
    /// Examples:
    ///
    /// ```python
    /// x1 = Component("X1", ports = {"1": supply, "2": Net},
    ///     nets = [["1", "2"]], type = "demo.Terminal")
    /// ```
    fn Component<'v>(
        name: &str,
        #[starlark(require = named)] ports: Option<Value<'v>>,
        #[starlark(require = named)] nets: Option<Value<'v>>,
        #[starlark(require = named)] r#type: Option<Value<'v>>,
        #[starlark(require = named)] attributes: Option<Value<'v>>,
        #[starlark(require = named)] aspects: Option<Value<'v>>,
        #[starlark(require = named)] parameters: Option<Value<'v>>,
        #[starlark(require = named)] conductors: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        // A cable: a part with no ports, whose value gives the ends of the
        // conductors that name it, `w.a1` and `w.b1` for conductor 1.
        let mut ends = vec![];
        if let Some(value) = conductors.filter(|v| !v.is_none()) {
            let dict = DictRef::from_value(value)
                .ok_or_else(|| anyhow!("conductors maps a conductor's id to the conductor"))?;
            for (id, conductor) in dict.iter() {
                let id = id
                    .unpack_str()
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| anyhow!("a conductor's id is a string that is not empty"))?;
                let conductor = conductor.downcast_ref::<ConductorValue>().ok_or_else(|| {
                    anyhow!("conductors maps a conductor's id to the conductor; {id} is not one")
                })?;
                let end = |end| EndValue {
                    id: conductor.id.clone(),
                    end,
                    shown: conductor.shown.clone(),
                    domain: conductor.domain.clone(),
                };
                ends.push((id.to_owned(), [end(0), end(1)]));
            }
        }
        let attributes = record(attributes, "attributes", false)?;
        let aspects = record(aspects, "aspects", true)?;
        let mut port_nets = BTreeMap::new();
        // What each port is given that is a net with more said about it:
        // ends to put there, terminations to record on them.
        let mut given: BTreeMap<String, Vec<Item>> = BTreeMap::new();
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
                    let what = format!("{name} port {key}");
                    let items = items(value, &what)?.ok_or_else(|| {
                        anyhow!(
                            "port {key}: expected a net, a port, a conductor, a conductor end or a termination; got {}",
                            value.get_type()
                        )
                    })?;
                    given.insert(key.to_owned(), items);
                    // Filled in once every value is read.
                    PortNet::Fresh {
                        domain: String::new(),
                        class: None,
                        open: false,
                    }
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
        if !port_nets.is_empty() {
            store.schematic_only(|schematic| {
                format!("{name} has ports: a part with ports is made in the schematic, {schematic}, and placed and wired in its layout sheet")
            })?;
        }
        let at = sheet_line(eval);
        let mut state = store.state.borrow_mut();
        // A parameter over several ports given one value puts its net on
        // all of them and its ends one to a port, in order; past the last
        // port the rest share it.
        let mut chosen: BTreeMap<String, Vec<Item>> = BTreeMap::new();
        for markings in aliases.values().filter(|m| m.len() > 1) {
            let values: Vec<Option<&Vec<Item>>> = markings.iter().map(|m| given.get(m)).collect();
            let Some(Some(first)) = values.first() else {
                continue;
            };
            if !values.iter().all(|v| v.is_some_and(|v| v == *first))
                || !first.iter().any(Item::leads)
            {
                continue;
            }
            let first = (*first).clone();
            let ends: Vec<&Item> = first.iter().filter(|i| i.leads()).collect();
            for (n, marking) in markings.iter().enumerate() {
                let share: Vec<Item> = if n + 1 == markings.len() {
                    ends.iter().skip(n).map(|i| (*i).clone()).collect()
                } else {
                    ends.get(n).map(|i| (*i).clone()).into_iter().collect()
                };
                given.insert(marking.clone(), first.clone());
                chosen.insert(marking.clone(), share);
            }
        }
        for (port, items) in &given {
            let net = state
                .build
                .unite_items(items, &format!("{name} port {port}"))?;
            port_nets.insert(port.clone(), PortNet::On(net));
        }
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
        for (port, items) in &given {
            state.build.admits(name, ty.as_deref(), port, items)?;
        }
        let built = state.build.component(ComponentSpec {
            name: name.to_owned(),
            pins: port_nets,
            nets,
            ty,
            attributes,
            aspects,
        })?;
        if let Some(lines) = sheet_lines(eval) {
            state.written.insert(built.path.clone(), lines);
        }
        for (port, items) in &given {
            let (id, _) = &built.ports[port];
            match chosen.get(port) {
                Some(share) => state
                    .build
                    .place_chosen(share, &To::Port(id.clone()), &at)?,
                None => state.build.place(items, &To::Port(id.clone()), &at)?,
            }
        }
        if !ends.is_empty() {
            return Ok(eval.heap().alloc(CableValue {
                shown: name.to_owned(),
                path: built.path,
                conductors: ends,
            }));
        }
        Ok(eval.heap().alloc(ComponentValue {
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
        }))
    }

    /// One built span of one net: a conductor or a pipe. In a schematic it
    /// is a value a sheet passes where a net is wanted; in a layout sheet
    /// it names the ports its ends land on, `a` and `b`, which are on one
    /// net already.
    ///
    /// A sheet normally states one through a library type (`ConductorType`,
    /// `CableType`); this is the primitive under them. Given a net, it is a
    /// span of that net, which may have more ports and more conductors.
    /// Given none, it makes its own the first time it is passed, named after
    /// it. Each place it is passed to gets one of its two ends, which are
    /// interchangeable: a port, an io of this module, or a child module's
    /// parameter, where the end lands on the one port of that net. A third
    /// is an error; an end passed nowhere is free, and a finding says so.
    ///
    /// # Arguments
    ///
    /// * `name`: its name in this module; a composed name is a list of parts.
    /// * `net`: the net it is a span of, when the sheet states one.
    /// * `a`: in a layout sheet, the port its end a lands on, or a
    ///   termination stated on one; the port is on a net already.
    /// * `b`: in a layout sheet, the port its end b lands on, on the same
    ///   net as end a's: a layout sheet connects nothing.
    /// * `by`: what builds it: `conductor` or `pipe`.
    /// * `domain`: its net type, `Net` or `Line`, when no net is given.
    /// * `designator`: what is printed on it, when that is not its name.
    /// * `type`: the library type's name, or a record with a `name`.
    /// * `cable`: the cable it is one of several in, by its name in this
    ///   module; its ends are then the cable's, by side.
    /// * `attributes`: its values, one flat map.
    /// * `aspects`: typed data by aspect name, such as `part`.
    ///
    /// Examples:
    ///
    /// ```python
    /// w1 = Connection("W1", by = "conductor",
    ///     attributes = {"colour": "RD", "gauge": mm2(0.75)})
    /// Component("X1", ports = {"1": w1})
    /// w2 = Connection("W2", a = f1.p2, b = x1.p1, by = "conductor")
    /// ```
    fn Connection<'v>(
        name: Value<'v>,
        net: Option<Value<'v>>,
        #[starlark(require = named)] a: Option<Value<'v>>,
        #[starlark(require = named)] b: Option<Value<'v>>,
        #[starlark(require = named)] by: &str,
        #[starlark(require = named)] domain: Option<Value<'v>>,
        #[starlark(require = named)] designator: Option<&str>,
        #[starlark(require = named)] r#type: Option<Value<'v>>,
        #[starlark(require = named)] cable: Option<Value<'v>>,
        #[starlark(require = named)] attributes: Option<Value<'v>>,
        #[starlark(require = named)] aspects: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        state_conductor(
            name,
            net,
            [a, b],
            by,
            domain,
            designator,
            r#type,
            cable,
            attributes,
            aspects,
            eval,
        )
    }

    /// Define a termination type: how a conductor end is finished, and with
    /// what parts. A sheet applies it by calling it with the end or ends it
    /// goes on, `FERRULE_05(w2.a1)`, or with a net, where it says how
    /// whatever conductor a crate derives to the port it is passed to ends.
    ///
    /// A sheet normally gets one from the library, where std's `Ferrule`,
    /// `TwinFerrule`, `Crimp`, `Lug` and `Bare` define it; this is the
    /// primitive under them. A termination is no component: nothing else
    /// can connect to it, and it adds no instance, port or net.
    ///
    /// # Arguments
    ///
    /// * `form`: how the end is finished: `bare`, `ferrule`, `twin-ferrule`,
    ///   `crimp`, `lug` or `solder`, the words a landing's forms use.
    /// * `parts`: the parts it puts on, each a `Part(...)`.
    /// * `takes`: how many ends one of it takes: 1, or 2 for a twin ferrule.
    /// * `gauge`: the conductor sizes it is for, each a size or a
    ///   `(from, to)` range in one unit; units are never converted.
    /// * `doc`: what the type is.
    ///
    /// Examples:
    ///
    /// ```python
    /// SLEEVE = Termination("solder", parts = [Part(kind = "sleeve")])
    /// x = Component("X1", ports = {"1": SLEEVE(w1)})
    /// ```
    fn Termination<'v>(
        form: &str,
        #[starlark(require = named)] parts: Option<Value<'v>>,
        #[starlark(require = named, default = 1)] takes: i32,
        #[starlark(require = named)] gauge: Option<Value<'v>>,
        #[starlark(require = named)] doc: Option<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<TerminationType> {
        ensure!(
            !form.trim().is_empty() && form.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "a termination's form is one lowercase word such as \"ferrule\"; got {form:?}"
        );
        ensure!(
            (1..=8).contains(&takes),
            "a termination takes one end or a few; got {takes}"
        );
        let parts = match parts.filter(|v| !v.is_none()) {
            None => vec![],
            Some(value) => match metadata(value, 0, false)? {
                serde_json::Value::Array(parts) => parts,
                _ => bail!("parts is a list of Part(...) records"),
            },
        };
        for part in &parts {
            ensure!(
                part.get("kind").is_some_and(serde_json::Value::is_string),
                "a termination part is a part record with a kind, such as Part(kind = \"ferrule\", ...)"
            );
        }
        let mut sizes = vec![];
        if let Some(value) = gauge.filter(|v| !v.is_none()) {
            let list = ListRef::from_value(value)
                .ok_or_else(|| anyhow!("gauge is a list of sizes and (from, to) ranges"))?;
            for entry in list.iter() {
                let quantity = |v: Value| -> anyhow::Result<pf_aspects::Quantity> {
                    serde_json::from_value(metadata(v, 0, false)?)
                        .map_err(|_| anyhow!("a gauge is a quantity such as mm2(0.5) or awg(24)"))
                };
                sizes.push(match TupleRef::from_value(entry) {
                    Some(range) if range.len() == 2 => {
                        let (low, high) =
                            (quantity(range.content()[0])?, quantity(range.content()[1])?);
                        ensure!(low.unit == high.unit, "a gauge range is in one unit");
                        pf_aspects::Size::Range([low, high])
                    }
                    Some(_) => bail!("a gauge range is a (from, to) pair"),
                    None => pf_aspects::Size::Size(quantity(entry)?),
                });
            }
        }
        // Every definition its own key, which the name it is assigned to
        // is kept under: std's `Ferrule` makes all of them on one line.
        static DEFINED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = DEFINED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let key = format!("{}#{n}", sheet_line(eval));
        Ok(TerminationType {
            key,
            form: form.to_owned(),
            parts,
            takes: takes as usize,
            gauge: sizes,
            doc: doc.and_then(crate::clean_doc),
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
        // What a reader is shown of the schematic is stated with it.
        if let Some(call) = match name {
            "presentation" => Some("Presentation"),
            "functions" => Some("Function"),
            "device" => Some("Channel"),
            _ => None,
        } {
            store.schematic_only(|schematic| {
                format!("{call} is the schematic's, {schematic}: it says what the parts are and do, not how they are built")
            })?;
        }
        let value = metadata(value, 0, true)
            .with_context(|| format!("aspect {name:?} must be JSON data"))?;
        // The statement in the sheet, not the std helper it went through.
        let stack = eval.call_stack();
        let site = (stack.frames.iter())
            .find_map(|frame| frame.location.as_ref())
            .map_or_else(|| location(eval), ToString::to_string);
        let mut state = store.state.borrow_mut();
        let path = state.build.current_mut().path.clone();
        // An appended item keeps its own line too, `name#n`, so an error
        // about one `Function(...)` among several points at that one.
        if append {
            let at = match state.build.current_mut().aspects.get(name) {
                Some(serde_json::Value::Array(items)) => items.len(),
                _ => 0,
            };
            state
                .aspect_sites
                .insert(format!("{path}: {name}#{at}"), site.clone());
        }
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
