// starlark_module emits wrappers for the public Component keyword signature.
#![allow(clippy::too_many_arguments)]

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, ensure, Context};
use pf_graph::{
    Attributes, Domain, Fill, InstanceKind, Landmark, LinkRole, Mating, MatingInterface, Part,
    PinRegion, Presentation, Representation, Shape, Stroke, Symbol, SymbolRef, TypeAspect,
    ViewKind,
};
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module,
    values::{
        dict::DictRef,
        list::ListRef,
        structs::{AllocStruct, StructRef},
        tuple::TupleRef,
        Heap, Value, ValueLike,
    },
};

use crate::{
    values::{
        ComponentValue, LinkValue, NetValue, PartValue, PortValue, RepresentationValue, SymbolValue,
    },
    Store,
};

/// The drawing lenses a symbol attachment may name, alongside "default".
pub(crate) const LENSES: [&str; 3] = ["overview", "electrical", "fluidic"];

pub(crate) fn store<'a>(eval: &'a Evaluator<'_, '_, '_>) -> anyhow::Result<&'a Store> {
    eval.extra
        .and_then(|extra| extra.downcast_ref::<Store>())
        .ok_or_else(|| anyhow!("Pathfinder evaluator context is missing"))
}

/// A net is named either by the author, in their own words, or by the parts
/// Pathfinder joins itself — an instance and its pin, an io lead and its field.
/// Joining is where the separator escaping belongs, so a composed name reads
/// back the way it was written while its ID keeps what makes it unique.
enum NetName {
    Authored(String),
    Composed(String),
}

fn net_name(value: Option<Value>, label: &str) -> anyhow::Result<Option<NetName>> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(None);
    };
    if let Some(text) = value.unpack_str() {
        return Ok(Some(NetName::Authored(text.to_owned())));
    }
    let parts = ListRef::from_value(value)
        .ok_or_else(|| anyhow!("{label} must be a string, a list of name parts, or None"))?;
    ensure!(!parts.is_empty(), "{label} needs at least one part");
    let joined = parts
        .iter()
        .map(|part| {
            part.unpack_str()
                .map(implicit_name)
                .ok_or_else(|| anyhow!("{label} parts must be strings"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?
        .join(".");
    Ok(Some(NetName::Composed(joined)))
}

fn net(domain: Domain, name: Option<Value>, eval: &Evaluator) -> anyhow::Result<NetValue> {
    let store = store(eval)?;
    store.require_instance()?;
    let label = net_name(
        name,
        if domain == Domain::Electrical {
            "net name"
        } else {
            "line name"
        },
    )?;
    let mut state = store.state.borrow_mut();
    let id = match label {
        None => state.builder.net(domain, None)?,
        Some(NetName::Authored(value)) => state.builder.net(domain, Some(&value))?,
        Some(NetName::Composed(value)) => state.builder.composed_net(domain, &value)?,
    };
    Ok(NetValue { id, domain })
}

/// A connection is made to a net, and a port stands for the net it is on.
pub(crate) fn net_value(value: Value) -> anyhow::Result<NetValue> {
    if let Some(port) = value.downcast_ref::<PortValue>() {
        return Ok(port.net.clone());
    }
    value.downcast_ref::<NetValue>().cloned().ok_or_else(|| {
        anyhow!(
            "expected a Net, Line, or component port; got {}",
            value.get_type()
        )
    })
}

fn optional_string(value: Option<Value>, label: &str) -> anyhow::Result<Option<String>> {
    value
        .filter(|v| !v.is_none())
        .map(|value| {
            value
                .unpack_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow!("{label} must be a string or None"))
        })
        .transpose()
}

/// Bound recursion so cyclic or excessively nested metadata produces a source
/// error. Check numbers and dict keys before JSON can coerce them to null/string.
pub(crate) fn metadata(value: Value, depth: usize) -> anyhow::Result<serde_json::Value> {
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
            .map(|v| metadata(v, depth + 1))
            .collect::<anyhow::Result<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    if let Some(tuple) = TupleRef::from_value(value) {
        return tuple
            .iter()
            .map(|v| metadata(v, depth + 1))
            .collect::<anyhow::Result<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    let mut result = serde_json::Map::new();
    if let Some(dict) = DictRef::from_value(value) {
        for (key, value) in dict.iter() {
            let key = key
                .unpack_str()
                .ok_or_else(|| anyhow!("metadata dictionary keys must be strings"))?;
            result.insert(key.into(), metadata(value, depth + 1)?);
        }
    } else if let Some(fields) = StructRef::from_value(value) {
        for (key, value) in fields.iter() {
            result.insert(key.as_str().into(), metadata(value, depth + 1)?);
        }
    } else {
        bail!("{} is not JSON data or a quantity", value.get_type());
    }
    Ok(serde_json::Value::Object(result))
}

pub(crate) fn attributes(value: Option<Value>, label: &str) -> anyhow::Result<Attributes> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(Attributes::new());
    };
    let dict = DictRef::from_value(value).ok_or_else(|| anyhow!("{label} must be a dictionary"))?;
    dict.iter()
        .map(|(key, value)| {
            let key = key
                .unpack_str()
                .ok_or_else(|| anyhow!("{label} keys must be strings"))?;
            let value = metadata(value, 0)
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

/// Dots separate the component and pin in implicit net names; escape authored
/// dots and percent signs so `a.b:c` and `a:b.c` cannot produce the same net ID.
/// The graph reads the escaping back off the composed name, so it stays an
/// identity mechanism and never reaches a drawing or a report.
pub(crate) fn implicit_name(value: &str) -> String {
    pf_graph::escape(value)
}

pub(crate) fn number(value: &serde_json::Value, label: &str) -> anyhow::Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| anyhow!("{label} must be a number"))
}

pub(crate) fn point(value: &serde_json::Value, label: &str) -> anyhow::Result<[f64; 2]> {
    let pair = value
        .as_array()
        .filter(|values| values.len() == 2)
        .ok_or_else(|| anyhow!("{label} must be two numbers"))?;
    Ok([number(&pair[0], label)?, number(&pair[1], label)?])
}

/// A symbol attachment is one drawing, or one drawing per lens or connection
/// domain: `symbol = Valve` or `symbol = {"default": Valve, "electrical": Coil}`.
/// The viewer prefers the active lens, then that lens's domain, then "default".
pub(crate) fn symbol_views(value: Value) -> anyhow::Result<Vec<(String, SymbolValue)>> {
    let one = |value: Value| {
        value
            .downcast_ref::<SymbolValue>()
            .cloned()
            .ok_or_else(|| anyhow!("symbol must be a symbol() value, or a dictionary of them"))
    };
    if let Some(dict) = DictRef::from_value(value) {
        let mut views = vec![];
        for (key, value) in dict.iter() {
            let key = key
                .unpack_str()
                .ok_or_else(|| anyhow!("symbol keys must be strings"))?;
            ensure!(
                key == "default" || LENSES.contains(&key),
                "unknown symbol view {key:?}; expected default, {}",
                LENSES.join(", ")
            );
            views.push((key.to_owned(), one(value)?));
        }
        ensure!(!views.is_empty(), "symbol needs at least one drawing");
        Ok(views)
    } else {
        Ok(vec![("default".to_owned(), one(value)?)])
    }
}

/// Register the drawings an instance uses and record its references. Contacts,
/// when the caller knows them, are checked here so a mistyped pin is a source
/// error rather than a silent fallback in the viewer.
pub(crate) fn attach_symbol(
    store: &Store,
    value: Value,
    contacts: Option<&BTreeSet<String>>,
) -> anyhow::Result<BTreeMap<String, SymbolRef>> {
    let mut refs = BTreeMap::new();
    for (view, used) in symbol_views(value)? {
        if let Some(contacts) = contacts {
            for (anchor, contact) in &used.anchors {
                ensure!(
                    contacts.contains(contact),
                    "{} binds anchor {anchor} to {contact:?}, which is not one of this component's pins",
                    used.symbol.id
                );
            }
        }
        let name = used.symbol.id.clone();
        store.state.borrow_mut().builder.symbol(used.symbol)?;
        refs.insert(
            view,
            SymbolRef {
                name,
                anchors: used.anchors,
            },
        );
    }
    Ok(refs)
}

/// Register the physical views a component declares and record its references.
/// A region names a contact, so the contacts are checked here: a mistyped pin
/// is a source error rather than an unclickable shape in the viewer.
pub(crate) fn attach_representations(
    store: &Store,
    value: Value,
    contacts: &BTreeSet<String>,
) -> anyhow::Result<Vec<String>> {
    let list = ListRef::from_value(value)
        .ok_or_else(|| anyhow!("representations must be a list of representation() values"))?;
    let mut ids = vec![];
    for value in list.iter() {
        let used = value
            .downcast_ref::<RepresentationValue>()
            .ok_or_else(|| anyhow!("representations must contain representation() values"))?;
        for region in &used.view.regions {
            ensure!(
                contacts.contains(&region.contact),
                "{} binds pin region {} to {:?}, which is not one of this component's pins",
                used.view.id,
                region.id,
                region.contact
            );
        }
        ensure!(
            !ids.contains(&used.view.id),
            "{} is attached to this component twice",
            used.view.id
        );
        ids.push(used.view.id.clone());
        store
            .state
            .borrow_mut()
            .builder
            .representation(used.view.clone())?;
    }
    Ok(ids)
}

/// Read the drawn paths shared by symbols and physical views.
fn strokes(value: Value, label: &str) -> anyhow::Result<Vec<Stroke>> {
    let paths = metadata(value, 0)?;
    let paths = paths
        .as_array()
        .ok_or_else(|| anyhow!("{label} must be a list of paths"))?;
    let mut strokes = vec![];
    for path in paths {
        let (d, fill) = match path {
            serde_json::Value::String(d) => (d.clone(), Fill::None),
            serde_json::Value::Object(fields) => (
                fields
                    .get("d")
                    .and_then(|d| d.as_str())
                    .ok_or_else(|| anyhow!("a drawn path needs d = \"...\""))?
                    .to_owned(),
                match fields.get("fill").and_then(|f| f.as_str()) {
                    None | Some("none") => Fill::None,
                    Some("surface") => Fill::Surface,
                    Some("ink") => Fill::Ink,
                    Some(other) => {
                        bail!("unknown fill {other:?}; expected none, surface, or ink")
                    }
                },
            ),
            _ => bail!("{label} takes path strings or {{\"d\": ..., \"fill\": ...}} dictionaries"),
        };
        strokes.push(Stroke { d, fill });
    }
    Ok(strokes)
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Define a drawn representation. Geometry is presentation only: paths are
    /// path data in the symbol's own coordinate space, and an anchor merely says
    /// where a connection reaches the drawing.
    fn symbol(
        name: &str,
        #[starlark(require = named)] size: Value,
        #[starlark(require = named)] draw: Value,
        #[starlark(require = named)] anchors: Value,
        #[starlark(require = named)] doc: Option<&str>,
    ) -> anyhow::Result<SymbolValue> {
        let [width, height] = point(&metadata(size, 0)?, "symbol size")?;
        let strokes = strokes(draw, "draw")?;
        let mut points = BTreeMap::new();
        let anchors = metadata(anchors, 0)?;
        for (anchor, value) in anchors
            .as_object()
            .ok_or_else(|| anyhow!("anchors must be a dictionary of points"))?
        {
            points.insert(anchor.clone(), point(value, &format!("anchor {anchor}"))?);
        }
        let doc = doc
            .map(|text| {
                crate::clean_doc(text).ok_or_else(|| anyhow!("symbol doc must not be empty"))
            })
            .transpose()?;
        let symbol = Symbol {
            id: name.to_owned(),
            width,
            height,
            draw: strokes,
            anchors: points,
            doc,
        };
        symbol.check()?;
        Ok(SymbolValue {
            symbol,
            anchors: BTreeMap::new(),
        })
    }

    /// Define a physical view of a component type: what one face of the real
    /// part looks like, in declared units, with an explicit clickable area per
    /// contact. Geometry is presentation; the contact names are the identity.
    fn representation(
        name: &str,
        #[starlark(require = named)] kind: &str,
        #[starlark(require = named)] size: Value,
        #[starlark(require = named)] draw: Value,
        #[starlark(require = named)] label: Option<&str>,
        #[starlark(require = named)] units: Option<&str>,
        #[starlark(require = named)] regions: Option<Value>,
        #[starlark(require = named)] landmarks: Option<Value>,
        #[starlark(require = named)] source: Option<&str>,
        #[starlark(require = named)] doc: Option<&str>,
    ) -> anyhow::Result<RepresentationValue> {
        let kind = match kind {
            "schematic" => ViewKind::Schematic,
            "mating-face" => ViewKind::MatingFace,
            "wire-entry" => ViewKind::WireEntry,
            "footprint" => ViewKind::Footprint,
            other => bail!(
                "unknown view kind {other:?}; expected schematic, mating-face, wire-entry, or footprint"
            ),
        };
        let [width, height] = point(&metadata(size, 0)?, "representation size")?;
        let mut declared = vec![];
        if let Some(regions) = regions.filter(|v| !v.is_none()) {
            let regions = metadata(regions, 0)?;
            let regions = regions
                .as_object()
                .ok_or_else(|| anyhow!("regions must be a dictionary keyed by region ID"))?;
            for (id, spec) in regions {
                let spec = spec
                    .as_object()
                    .ok_or_else(|| anyhow!("region {id} must be a dictionary"))?;
                for key in spec.keys() {
                    ensure!(
                        matches!(key.as_str(), "contact" | "label" | "circle" | "rect"),
                        "region {id}: undeclared field {key:?}"
                    );
                }
                // A region's contact defaults to its own ID, so the common case
                // of one area per contact needs saying only once.
                let contact = match spec.get("contact") {
                    None => id.clone(),
                    Some(value) => value
                        .as_str()
                        .ok_or_else(|| anyhow!("region {id}: contact must be a string"))?
                        .to_owned(),
                };
                let shape = match (spec.get("circle"), spec.get("rect")) {
                    (Some(circle), None) => {
                        let values = circle
                            .as_array()
                            .filter(|v| v.len() == 3)
                            .ok_or_else(|| anyhow!("region {id}: circle is (cx, cy, r)"))?;
                        Shape::Circle {
                            cx: number(&values[0], "circle cx")?,
                            cy: number(&values[1], "circle cy")?,
                            r: number(&values[2], "circle r")?,
                        }
                    }
                    (None, Some(rect)) => {
                        let values = rect
                            .as_array()
                            .filter(|v| v.len() == 4)
                            .ok_or_else(|| anyhow!("region {id}: rect is (x, y, width, height)"))?;
                        Shape::Rect {
                            x: number(&values[0], "rect x")?,
                            y: number(&values[1], "rect y")?,
                            width: number(&values[2], "rect width")?,
                            height: number(&values[3], "rect height")?,
                        }
                    }
                    _ => bail!("region {id} needs exactly one of circle or rect"),
                };
                declared.push(PinRegion {
                    id: id.clone(),
                    contact,
                    shape,
                    label: spec
                        .get("label")
                        .map(|v| {
                            v.as_str()
                                .map(str::to_owned)
                                .ok_or_else(|| anyhow!("region {id}: label must be a string"))
                        })
                        .transpose()?,
                });
            }
        }
        let mut named = vec![];
        if let Some(landmarks) = landmarks.filter(|v| !v.is_none()) {
            let landmarks = metadata(landmarks, 0)?;
            let landmarks = landmarks
                .as_object()
                .ok_or_else(|| anyhow!("landmarks must be a dictionary keyed by landmark ID"))?;
            for (id, spec) in landmarks {
                let spec = spec
                    .as_object()
                    .ok_or_else(|| anyhow!("landmark {id} must be a dictionary"))?;
                for key in spec.keys() {
                    ensure!(
                        matches!(key.as_str(), "label" | "at"),
                        "landmark {id}: undeclared field {key:?}"
                    );
                }
                named.push(Landmark {
                    id: id.clone(),
                    label: spec
                        .get("label")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| anyhow!("landmark {id} needs a label"))?
                        .to_owned(),
                    at: point(
                        spec.get("at")
                            .ok_or_else(|| anyhow!("landmark {id} needs a point"))?,
                        &format!("landmark {id}"),
                    )?,
                });
            }
        }
        let view = Representation {
            id: name.to_owned(),
            kind,
            label: label.unwrap_or_else(|| kind.label()).to_owned(),
            units: units.unwrap_or("mm").to_owned(),
            width,
            height,
            draw: strokes(draw, "draw")?,
            landmarks: named,
            regions: declared,
            source: source.map(str::to_owned),
            doc: doc
                .map(|text| {
                    crate::clean_doc(text)
                        .ok_or_else(|| anyhow!("representation doc must not be empty"))
                })
                .transpose()?,
        };
        view.check()?;
        Ok(RepresentationValue { view })
    }

    fn Net(name: Option<Value>, eval: &mut Evaluator) -> anyhow::Result<NetValue> {
        net(Domain::Electrical, name, eval)
    }

    fn Line(name: Option<Value>, eval: &mut Evaluator) -> anyhow::Result<NetValue> {
        net(Domain::Fluidic, name, eval)
    }

    fn Part(#[starlark(kwargs)] kwargs: Value) -> anyhow::Result<PartValue> {
        Ok(PartValue {
            attrs: attributes(Some(kwargs), "Part")?,
        })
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

    /// Declare a link between two of a component's own pins, by the names the
    /// component gives them: `link("A.1", "B.1", role = "conductor", kind =
    /// "core", gauge = mm2(0.5))`. The role is what the link physically is —
    /// `conductor`, `screen` or `contact` — and `kind` describes it for a
    /// reader. Pass it to `Component(links = [...])`; it is data until then.
    fn link(
        a: &str,
        b: &str,
        #[starlark(require = named, default = "conductor")] role: &str,
        #[starlark(require = named)] kind: Option<&str>,
        #[starlark(kwargs)] kwargs: Value,
    ) -> anyhow::Result<LinkValue> {
        let role = match role {
            "conductor" => LinkRole::Conductor,
            "screen" => LinkRole::Screen,
            "contact" => LinkRole::Contact,
            other => bail!("unknown link role {other:?}; expected conductor, screen, or contact"),
        };
        ensure!(
            kind.is_none_or(|kind| !kind.trim().is_empty()),
            "link kind must not be blank"
        );
        ensure!(
            a != b,
            "a link joins two pins; {a:?} cannot be both of its ends"
        );
        Ok(LinkValue {
            a: a.to_owned(),
            b: b.to_owned(),
            role,
            kind: kind.map(|kind| kind.trim().to_owned()),
            attrs: attributes(Some(kwargs), "link")?,
        })
    }

    fn Component(
        name: &str,
        #[starlark(require = named)] pins: Option<Value>,
        #[starlark(require = named)] pin_aliases: Option<Value>,
        #[starlark(require = named)] part: Option<Value>,
        #[starlark(require = named)] links: Option<Value>,
        #[starlark(require = named)] attributes: Option<Value>,
        #[starlark(require = named)] r#type: Option<Value>,
        #[starlark(require = named)] purpose: Option<Value>,
        #[starlark(require = named)] tag: Option<Value>,
        #[starlark(require = named)] doc: Option<&str>,
        #[starlark(require = named)] symbol: Option<Value>,
        #[starlark(require = named)] representations: Option<Value>,
        #[starlark(require = named)] mating: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<ComponentValue> {
        let attributes = self::attributes(attributes, "attributes")?;
        // The `type` aspect is what a ComponentType states about every
        // instance; a hand-written component has none.
        let component_type = r#type
            .filter(|v| !v.is_none())
            .map(|value| -> anyhow::Result<TypeAspect> {
                serde_json::from_value(metadata(value, 0)?)
                    .context("type must be a dictionary of name, schema, and datasheet")
            })
            .transpose()?;
        let presentation = optional_string(purpose, "purpose")?
            .map(|purpose| -> anyhow::Result<Presentation> {
                ensure!(!purpose.trim().is_empty(), "purpose must not be empty");
                Ok(Presentation {
                    purpose: Some(purpose.trim().into()),
                    ..Presentation::default()
                })
            })
            .transpose()?;
        let tag = optional_string(tag, "tag")?;
        let doc = doc
            .map(|text| {
                crate::clean_doc(text).ok_or_else(|| anyhow!("Component doc must not be empty"))
            })
            .transpose()?;
        let part = part
            .filter(|v| !v.is_none())
            .map(|v| {
                v.downcast_ref::<PartValue>()
                    .map(|p| Part {
                        attrs: p.attrs.clone(),
                    })
                    .ok_or_else(|| anyhow!("part must be a Part or None"))
            })
            .transpose()?;
        let mut pin_nets = BTreeMap::new();
        if let Some(pins) = pins.filter(|v| !v.is_none()) {
            if let Some(dict) = DictRef::from_value(pins) {
                for (key, value) in dict.iter() {
                    let key = key
                        .unpack_str()
                        .ok_or_else(|| anyhow!("pin names must be strings"))?;
                    pin_nets.insert(
                        key.to_owned(),
                        if value.is_none() {
                            None
                        } else {
                            Some(net_value(value)?)
                        },
                    );
                }
            } else if let Some(list) = ListRef::from_value(pins) {
                for value in list.iter() {
                    let key = value
                        .unpack_str()
                        .ok_or_else(|| anyhow!("pin names must be strings"))?;
                    ensure!(!pin_nets.contains_key(key), "duplicate pin: {key}");
                    pin_nets.insert(key.to_owned(), None);
                }
            } else {
                bail!("pins must be a dictionary of nets or a list of pin names");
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
        let mut declared_links = vec![];
        if let Some(links) = links.filter(|v| !v.is_none()) {
            let list = ListRef::from_value(links)
                .ok_or_else(|| anyhow!("links must be a list of link() declarations"))?;
            for value in list.iter() {
                let link = value
                    .downcast_ref::<LinkValue>()
                    .ok_or_else(|| anyhow!("links must contain link() declarations"))?
                    .clone();
                for end in [&link.a, &link.b] {
                    ensure!(
                        pin_nets.contains_key(end),
                        "link names pin {end:?}, which is not one of this component's pins"
                    );
                }
                declared_links.push(link);
            }
        }
        let store = store(eval)?;
        store.require_instance()?;
        let contacts: BTreeSet<String> = pin_nets.keys().cloned().collect();
        let symbol = symbol
            .filter(|v| !v.is_none())
            .map(|value| attach_symbol(store, value, Some(&contacts)))
            .transpose()?
            .unwrap_or_default();
        let representations = representations
            .filter(|v| !v.is_none())
            .map(|value| attach_representations(store, value, &contacts))
            .transpose()?
            .unwrap_or_default();
        // A cavity is a hole in a housing, not an electrical connection. Only
        // the termination record crosses between them, so only it is checked
        // against this component's pins.
        let mating = mating
            .filter(|v| !v.is_none())
            .map(|value| -> anyhow::Result<MatingInterface> {
                let mating: MatingInterface = serde_json::from_value(metadata(value, 0)?)
                    .context("mating must be a MatingInterface() record")?;
                for (cavity, port) in &mating.terminations {
                    ensure!(
                        contacts.contains(port),
                        "mating interface {} terminates cavity {cavity} at {port:?}, which is not one of this component's pins",
                        mating.id()
                    );
                }
                Ok(mating)
            })
            .transpose()?;
        let filename = store.contexts.borrow().last().unwrap().label.clone();
        let mut state = store.state.borrow_mut();
        let path = state
            .builder
            .begin_instance(name, &filename, InstanceKind::Component)?;
        {
            let instance = state.builder.current_instance_mut();
            instance.part = part;
            instance.attributes = attributes;
            instance.component_type = component_type;
            instance.presentation = presentation;
            instance.tag = tag;
            instance.doc = doc;
            instance.symbol = symbol;
            instance.representations = representations;
            instance.mating = mating.map(|interface| Mating::new(Some(interface)));
        }
        let mut pins = BTreeMap::new();
        for (pin, supplied) in pin_nets {
            let net = match supplied {
                Some(net) => net,
                None => NetValue {
                    id: state.builder.composed_net(
                        Domain::Electrical,
                        &format!("{}.{}", implicit_name(name), implicit_name(&pin)),
                    )?,
                    domain: Domain::Electrical,
                },
            };
            let id = state.builder.port(&pin, &net.id)?;
            pins.insert(
                pin.clone(),
                PortValue {
                    id,
                    component: path.clone(),
                    name: pin,
                    net,
                },
            );
        }
        for link in declared_links {
            state.builder.link(
                &link.a,
                &link.b,
                link.role,
                link.kind.as_deref(),
                link.attrs,
            )?;
        }
        state.builder.end_instance()?;
        Ok(ComponentValue {
            path,
            pins,
            pin_aliases: aliases,
        })
    }
}
