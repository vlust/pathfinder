use std::{collections::BTreeMap, fmt};

use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use pf_ir::Attributes;
use starlark::{
    environment::Globals,
    eval::{Arguments, Evaluator},
    starlark_simple_value,
    values::{
        dict::AllocDict,
        dict::DictRef,
        list::ListRef,
        starlark_value,
        structs::{AllocStruct, StructRef},
        tuple::{AllocTuple, TupleRef},
        Heap, NoSerialize, ProvidesStaticType, StarlarkPagablePanic, StarlarkValue, Value,
        ValueLike,
    },
};

use crate::{
    build::Item,
    globals,
    terminations::TerminationValue,
    values::{ConductorValue, EndValue, NetType, NetValue, PortValue},
    Store,
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TypeSpec {
    /// A net of one domain, and the class its type states, if any.
    Net(String, Option<String>),
    Interface(Box<InterfaceSpec>),
    Array(Box<TypeSpec>, usize),
    Scalar(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InterfaceSpec {
    pub key: String,
    pub fields: BTreeMap<String, TypeSpec>,
    pub field_order: Vec<String>,
    pub attrs: Attributes,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum IoValue {
    Net(NetValue),
    Bundle(BundleValue),
    Array(Vec<IoValue>),
    /// An interface field given a conductor, an end or a termination: the
    /// net it is, and the values themselves, which reading the field gives
    /// back. Passed to a module, each end is handed on.
    Lead {
        net: NetValue,
        values: Vec<Lead>,
        list: bool,
    },
}

/// One value an interface field was given that carries an end.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Lead {
    Net(NetValue),
    Conductor(ConductorValue),
    End(EndValue),
    Termination(TerminationValue),
}

impl Lead {
    pub fn alloc<'v>(&self, heap: Heap<'v>) -> Value<'v> {
        match self {
            Self::Net(v) => heap.alloc(v.clone()),
            Self::Conductor(v) => heap.alloc(v.clone()),
            Self::End(v) => heap.alloc(v.clone()),
            Self::Termination(v) => heap.alloc(v.clone()),
        }
    }

    fn from_value(value: Value) -> Option<Self> {
        if let Some(v) = value.downcast_ref::<ConductorValue>() {
            return Some(Self::Conductor(v.clone()));
        }
        if let Some(v) = value.downcast_ref::<EndValue>() {
            return Some(Self::End(v.clone()));
        }
        if let Some(v) = value.downcast_ref::<TerminationValue>() {
            return Some(Self::Termination(v.clone()));
        }
        globals::net_value(value).ok().map(Self::Net)
    }

    /// What it carries, as the evaluator places it.
    pub fn item(&self) -> Item {
        match self {
            Self::Net(v) => Item::Net(v.id.clone()),
            Self::Conductor(v) => Item::Conductor(v.id.clone()),
            Self::End(v) => Item::End(v.id.clone(), v.end),
            Self::Termination(v) => Item::Termination(Box::new(v.applied.clone())),
        }
    }

    /// A value, or a list of them, that carries an end: the values, and
    /// whether they were a list. None for anything else.
    pub fn values(value: Value) -> Option<(Vec<Self>, bool)> {
        let (values, list) = (vec![value], false);
        let leads: Vec<Self> = values
            .into_iter()
            .map(Self::from_value)
            .collect::<Option<_>>()?;
        leads
            .iter()
            .any(|l| l.item().leads())
            .then_some((leads, list))
    }
}

impl IoValue {
    pub fn alloc<'v>(&self, heap: Heap<'v>) -> Value<'v> {
        match self {
            Self::Net(net) => heap.alloc(net.clone()),
            Self::Bundle(bundle) => heap.alloc(bundle.clone()),
            Self::Array(values) => {
                heap.alloc(values.iter().map(|v| v.alloc(heap)).collect::<Vec<_>>())
            }
            Self::Lead { values, list, .. } => match (&values[..], list) {
                ([one], false) => one.alloc(heap),
                _ => heap.alloc(values.iter().map(|v| v.alloc(heap)).collect::<Vec<_>>()),
            },
        }
    }

    /// Every field that carries ends, by its field path under `name`, with
    /// what it carries: the leads of an io that is an interface of ends.
    pub fn leads(&self, name: &str, out: &mut Vec<(String, Vec<Item>)>) {
        match self {
            Self::Net(_) => {}
            Self::Lead { values, .. } => {
                out.push((name.to_owned(), values.iter().map(Lead::item).collect()))
            }
            Self::Bundle(bundle) => {
                for field in &bundle.spec.field_order {
                    if let Some(value) = bundle.fields.get(field) {
                        value.leads(&format!("{name}.{field}"), out);
                    }
                }
            }
            Self::Array(values) => {
                for (i, value) in values.iter().enumerate() {
                    value.leads(&format!("{name}[{i}]"), out);
                }
            }
        }
    }

    /// The same, with every end it carries handed on as the net it is: what
    /// a child module is given.
    pub fn hand_on(self, child: &str, eval: &Evaluator) -> anyhow::Result<Self> {
        Ok(match self {
            Self::Lead { values, .. } => {
                let items: Vec<Item> = values.iter().map(Lead::item).collect();
                Self::Net(globals::hand_on(&items, "an interface field", child, eval)?)
            }
            Self::Bundle(mut bundle) => {
                for value in bundle.fields.values_mut() {
                    *value = value.clone().hand_on(child, eval)?;
                }
                Self::Bundle(bundle)
            }
            Self::Array(values) => Self::Array(
                values
                    .into_iter()
                    .map(|v| v.hand_on(child, eval))
                    .collect::<anyhow::Result<_>>()?,
            ),
            net @ Self::Net(_) => net,
        })
    }

    /// Every net this connection is made of, by its field path under `name`:
    /// `x10.loop_p`, `rtd[0].p`. A module's io is recorded this way, each
    /// field its own net.
    /// Every field's net, in the order the interface declares its fields.
    pub fn fields(&self, name: &str, out: &mut Vec<(String, NetValue)>) {
        match self {
            Self::Net(net) | Self::Lead { net, .. } => out.push((name.to_owned(), net.clone())),
            Self::Bundle(bundle) => {
                for field in &bundle.spec.field_order {
                    if let Some(value) = bundle.fields.get(field) {
                        value.fields(&format!("{name}.{field}"), out);
                    }
                }
            }
            Self::Array(values) => {
                for (i, value) in values.iter().enumerate() {
                    value.fields(&format!("{name}[{i}]"), out);
                }
            }
        }
    }

    /// The net ids, in the shape the connection has: a bundle as a record of
    /// its fields, an array as a list.
    pub fn json(&self) -> serde_json::Value {
        match self {
            Self::Net(net) | Self::Lead { net, .. } => net.id.clone().into(),
            Self::Bundle(bundle) => serde_json::Value::Object(
                bundle
                    .fields
                    .iter()
                    .map(|(field, value)| (field.clone(), value.json()))
                    .collect(),
            ),
            Self::Array(values) => values.iter().map(Self::json).collect(),
        }
    }

    pub fn from_value(value: Value) -> anyhow::Result<Self> {
        if let Some(net) = value.downcast_ref::<NetValue>() {
            return Ok(Self::Net(net.clone()));
        }
        // A port connects at its net: passing `x.a` is connecting to x's port a.
        if let Some(port) = value.downcast_ref::<PortValue>() {
            return Ok(Self::Net(port.net.clone()));
        }
        if let Some(bundle) = value.downcast_ref::<BundleValue>() {
            return Ok(Self::Bundle(bundle.clone()));
        }
        if let Some(list) = ListRef::from_value(value) {
            return list
                .iter()
                .map(Self::from_value)
                .collect::<anyhow::Result<Vec<_>>>()
                .map(Self::Array);
        }
        bail!(
            "expected a net, interface bundle, or array of connections; got {}",
            value.get_type()
        )
    }
}

impl TypeSpec {
    pub fn from_value(value: Value, globals: &Globals) -> anyhow::Result<Self> {
        if let Some(itf) = value.downcast_ref::<InterfaceValue>() {
            return Ok(Self::Interface(Box::new(itf.spec.clone())));
        }
        if let Some(array) = value.downcast_ref::<ArrayType>() {
            return Ok(Self::Array(Box::new(array.element.clone()), array.len));
        }
        if let Some(net) = value.downcast_ref::<NetType>() {
            return Ok(Self::Net(net.domain.clone(), net.class.clone()));
        }
        if let Some(unit) = value.downcast_ref::<crate::units::UnitValue>() {
            return Ok(Self::Scalar(unit.unit.name.into()));
        }
        for (name, native) in globals.iter() {
            if value.ptr_eq(native.to_value()) {
                return match name {
                    "str" | "int" | "float" | "bool" | "list" | "dict" | "Interface" => {
                        Ok(Self::Scalar(name.into()))
                    }
                    _ => Err(anyhow!("{name} is not a supported declaration type")),
                };
            }
        }
        bail!("expected a supported type, got {value}")
    }

    pub fn alloc<'v>(&self, heap: Heap<'v>, globals: &Globals) -> Value<'v> {
        match self {
            Self::Interface(spec) => heap.alloc(InterfaceValue {
                spec: *spec.clone(),
                name: Default::default(),
            }),
            Self::Array(element, len) => heap.alloc(ArrayType {
                element: *element.clone(),
                len: *len,
            }),
            Self::Net(domain, class) => heap.alloc(NetType {
                domain: domain.clone(),
                class: class.clone(),
            }),
            Self::Scalar(name) => globals
                .iter()
                .find(|(n, _)| n == name)
                .expect("only registered type names are stored")
                .1
                .to_value(),
        }
    }

    pub fn is_io(&self) -> bool {
        match self {
            Self::Scalar(_) => false,
            Self::Array(element, _) => element.is_io(),
            _ => true,
        }
    }

    pub fn matches_io(&self, value: &IoValue) -> bool {
        match (self, value) {
            (Self::Net(domain, _), IoValue::Net(net) | IoValue::Lead { net, .. }) => {
                *domain == net.domain
            }
            (Self::Interface(expected), IoValue::Bundle(bundle)) => **expected == bundle.spec,
            (Self::Array(element, len), IoValue::Array(values)) => {
                values.len() == *len && values.iter().all(|v| element.matches_io(v))
            }
            _ => false,
        }
    }

    /// Give every net in `value` the class its field's type states. A field
    /// typed `Dc24` makes whatever net fills it a `dc24v` net, whether the
    /// caller passed one or the field made its own.
    pub fn classify(&self, value: &IoValue, eval: &Evaluator) -> anyhow::Result<()> {
        match (self, value) {
            (Self::Net(_, Some(class)), IoValue::Net(net) | IoValue::Lead { net, .. }) => {
                globals::classify(net, class, eval)
            }
            (Self::Interface(spec), IoValue::Bundle(bundle)) => {
                for (field, ty) in &spec.fields {
                    if let Some(value) = bundle.fields.get(field) {
                        ty.classify(value, eval)?;
                    }
                }
                Ok(())
            }
            (Self::Array(element, _), IoValue::Array(values)) => values
                .iter()
                .try_for_each(|value| element.classify(value, eval)),
            _ => Ok(()),
        }
    }

    pub fn label(&self, store: &Store) -> String {
        match self {
            Self::Net(domain, _) => match domain.as_str() {
                "electrical" => "Net".into(),
                "fluidic" => "Line".into(),
                other => format!("net({other:?})"),
            },
            // A unit stands for its kind: `voltage`, or `mm` alone.
            Self::Scalar(name) => {
                crate::units::named(name).map_or(name.clone(), |unit| unit.kind.to_owned())
            }
            Self::Interface(spec) => store
                .interface_names
                .borrow()
                .get(&spec.key)
                .cloned()
                .unwrap_or_else(|| spec.key.clone()),
            Self::Array(element, len) => format!("array({}, {len})", element.label(store)),
        }
    }
}

/// One instance of an interface: a net per field. It is a value in the sheet
/// and nothing in the design; each of its nets is a net like any other.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct BundleValue {
    #[allocative(skip)]
    pub spec: InterfaceSpec,
    #[allocative(skip)]
    pub fields: BTreeMap<String, IoValue>,
    /// The name its interface was exported under when it was made, which
    /// `bundle.interface` gives back with the interface.
    #[allocative(skip)]
    pub interface: Option<String>,
}
starlark_simple_value!(BundleValue);
impl fmt::Display for BundleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bundle({})", self.spec.field_order.join(", "))
    }
}
#[starlark_value(type = "bundle")]
impl<'v> StarlarkValue<'v> for BundleValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        // Its interface's fields in the order it declares them, and the
        // interface it is of; an interface reserves both names, so no field
        // is called so.
        if name == "fields" {
            return Some(heap.alloc(self.spec.field_order.clone()));
        }
        if name == "interface" {
            let name = std::sync::OnceLock::new();
            if let Some(exported) = &self.interface {
                let _ = name.set(exported.clone());
            }
            return Some(heap.alloc(InterfaceValue {
                spec: self.spec.clone(),
                name,
            }));
        }
        self.fields.get(name).map(|v| v.alloc(heap))
    }
    fn dir_attr(&self) -> Vec<String> {
        self.fields.keys().cloned().collect()
    }
    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let name = index
            .unpack_str()
            .ok_or_else(|| starlark::Error::new_other(anyhow!("bundle field must be a string")))?;
        self.get_attr(name, heap)
            .ok_or_else(|| starlark::Error::new_other(anyhow!("unknown interface field {name}")))
    }
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct InterfaceValue {
    #[allocative(skip)]
    pub spec: InterfaceSpec,
    /// The name it is exported under, once a sheet assigns it: what an
    /// error and a type's record call it.
    #[allocative(skip)]
    pub name: std::sync::OnceLock<String>,
}
starlark_simple_value!(InterfaceValue);
impl fmt::Display for InterfaceValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name.get() {
            Some(name) => f.write_str(name),
            None => write!(f, "interface({})", self.spec.key),
        }
    }
}
#[starlark_value(type = "interface")]
impl<'v> StarlarkValue<'v> for InterfaceValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        if name == "fields" {
            return Some(heap.alloc(self.spec.field_order.clone()));
        }
        if name == "name" {
            return Some(heap.alloc(self.to_string()));
        }
        // Where it is declared, which is what tells two interfaces apart: a
        // type's record states it beside the name, so a build that reads
        // the record compares interfaces as the evaluator does.
        if name == "declared" {
            return Some(heap.alloc(self.spec.key.as_str()));
        }
        self.spec.attrs.get(name).map(|v| alloc_json(v, heap, true))
    }
    fn dir_attr(&self) -> Vec<String> {
        ["fields", "name", "declared"]
            .into_iter()
            .map(String::from)
            .chain(self.spec.attrs.keys().cloned())
            .collect()
    }
    fn export_as(&self, name: &str, eval: &mut Evaluator<'v, '_, '_>) -> starlark::Result<()> {
        globals::store(eval)
            .map_err(starlark::Error::new_other)?
            .interface_names
            .borrow_mut()
            .entry(self.spec.key.clone())
            .or_insert_with(|| name.into());
        let _ = self.name.set(name.into());
        Ok(())
    }
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other
            .downcast_ref::<Self>()
            .is_some_and(|v| self.spec == v.spec))
    }
    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let result = (|| -> anyhow::Result<_> {
            globals::store(eval)?.schematic_only(|schematic| {
                format!("an interface instance is made in the schematic, {schematic}: its fields are nets")
            })?;
            let positions = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .collect::<Vec<_>>();
            ensure!(
                positions.len() <= 1,
                "an interface instance takes at most one positional argument, its name"
            );
            // A string is the author's name for the instance; a list is the
            // parts of a name Pathfinder composes, as for a net.
            let name = positions
                .first()
                .map(|v| -> anyhow::Result<String> {
                    if let Some(text) = v.unpack_str() {
                        return Ok(pf_ir::escape(text));
                    }
                    let parts = ListRef::from_value(*v).filter(|parts| !parts.is_empty());
                    let parts = parts.ok_or_else(|| {
                        anyhow!(
                            "an interface instance's name must be a string or a list of name parts"
                        )
                    })?;
                    Ok(parts
                        .iter()
                        .map(|part| {
                            part.unpack_str()
                                .map(pf_ir::escape)
                                .ok_or_else(|| anyhow!("name parts must be strings"))
                        })
                        .collect::<anyhow::Result<Vec<_>>>()?
                        .join("."))
                })
                .transpose()?;
            let mut fields = BTreeMap::new();
            for (key, value) in args.names_map().map_err(|e| e.into_anyhow())? {
                // A field takes what a port takes: a conductor's end given
                // for a field is the net it is, handed on.
                globals::no_list_of_ends(value, &format!("field {}", key.as_str()))?;
                let field = match Lead::values(value) {
                    Some((values, list)) => {
                        let items: Vec<Item> = values.iter().map(Lead::item).collect();
                        let store = globals::store(eval)?;
                        store.require_instance()?;
                        let net = (store.state.borrow_mut().build)
                            .unite_items(&items, &format!("field {}", key.as_str()))?;
                        IoValue::Lead { net, values, list }
                    }
                    None => IoValue::from_value(value)?,
                };
                fields.insert(key.as_str().to_owned(), field);
            }
            let store = globals::store(eval)?;
            store.require_instance()?;
            // Naming follows assignment: an explicit name wins. An instance
            // given every field has no net of its own to name and needs none.
            let name = name.or_else(|| store.assigned_name(eval).map(|name| pf_ir::escape(&name)));
            let bundle = store.construct_bundle(&self.spec, name.as_deref(), fields, false)?;
            TypeSpec::Interface(Box::new(self.spec.clone()))
                .classify(&IoValue::Bundle(bundle.clone()), eval)?;
            Ok(bundle)
        })();
        result
            .map(|bundle| eval.heap().alloc(bundle))
            .map_err(starlark::Error::new_other)
    }
}

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ArrayType {
    #[allocative(skip)]
    pub element: TypeSpec,
    pub len: usize,
}
starlark_simple_value!(ArrayType);
impl fmt::Display for ArrayType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "array({:?}, {})", self.element, self.len)
    }
}
#[starlark_value(type = "array")]
impl<'v> StarlarkValue<'v> for ArrayType {}

/// Owned arguments cross fresh Starlark heaps without sharing mutable values.
#[derive(Debug, Clone)]
pub(crate) enum Argument {
    Json(serde_json::Value),
    Type(TypeSpec),
    Io(IoValue),
    List(Vec<Argument>),
    Tuple(Vec<Argument>),
    Map(BTreeMap<String, Argument>),
    Struct(BTreeMap<String, Argument>),
}

impl Argument {
    pub fn capture(value: Value, globals: &Globals, depth: usize) -> anyhow::Result<Self> {
        ensure!(
            depth < 64,
            "module argument is cyclic or exceeds 64 nesting levels"
        );
        if let Ok(ty) = TypeSpec::from_value(value, globals) {
            return Ok(Self::Type(ty));
        }
        if value.downcast_ref::<NetValue>().is_some()
            || value.downcast_ref::<PortValue>().is_some()
            || value.downcast_ref::<BundleValue>().is_some()
        {
            return Ok(Self::Io(IoValue::from_value(value)?));
        }
        if let Some(list) = ListRef::from_value(value) {
            return list
                .iter()
                .map(|v| Self::capture(v, globals, depth + 1))
                .collect::<anyhow::Result<Vec<_>>>()
                .map(Self::List);
        }
        if let Some(tuple) = TupleRef::from_value(value) {
            return tuple
                .iter()
                .map(|v| Self::capture(v, globals, depth + 1))
                .collect::<anyhow::Result<Vec<_>>>()
                .map(Self::Tuple);
        }
        if let Some(dict) = DictRef::from_value(value) {
            return dict
                .iter()
                .map(|(k, v)| {
                    Ok((
                        k.unpack_str()
                            .ok_or_else(|| anyhow!("module argument keys must be strings"))?
                            .into(),
                        Self::capture(v, globals, depth + 1)?,
                    ))
                })
                .collect::<anyhow::Result<_>>()
                .map(Self::Map);
        }
        if let Some(fields) = StructRef::from_value(value) {
            return fields
                .iter()
                .map(|(k, v)| Ok((k.as_str().into(), Self::capture(v, globals, depth + 1)?)))
                .collect::<anyhow::Result<_>>()
                .map(Self::Struct);
        }
        Ok(Self::Json(globals::metadata(value, depth, false)?))
    }

    /// The same, with every end an interface instance in it carries handed
    /// on to `child` as the net it is.
    pub fn hand_on(self, child: &str, eval: &Evaluator) -> anyhow::Result<Self> {
        let all = |values: Vec<Self>| -> anyhow::Result<Vec<Self>> {
            values.into_iter().map(|v| v.hand_on(child, eval)).collect()
        };
        Ok(match self {
            Self::Io(io) => Self::Io(io.hand_on(child, eval)?),
            Self::List(values) => Self::List(all(values)?),
            Self::Tuple(values) => Self::Tuple(all(values)?),
            other => other,
        })
    }

    pub fn alloc<'v>(&self, heap: Heap<'v>, globals: &Globals) -> Value<'v> {
        match self {
            Self::Json(value) => alloc_json(value, heap, false),
            Self::Type(ty) => ty.alloc(heap, globals),
            Self::Io(io) => io.alloc(heap),
            Self::List(values) => heap.alloc(
                values
                    .iter()
                    .map(|v| v.alloc(heap, globals))
                    .collect::<Vec<_>>(),
            ),
            Self::Tuple(values) => {
                heap.alloc(AllocTuple(values.iter().map(|v| v.alloc(heap, globals))))
            }
            Self::Map(fields) => heap.alloc(AllocDict(
                fields
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.alloc(heap, globals))),
            )),
            Self::Struct(fields) => heap.alloc(AllocStruct(
                fields
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.alloc(heap, globals))),
            )),
        }
    }

    pub fn json(&self, store: &Store) -> serde_json::Value {
        match self {
            Self::Json(value) => value.clone(),
            Self::Type(ty) => serde_json::json!({"type": ty.label(store)}),
            Self::Io(value) => value.json(),
            Self::List(values) | Self::Tuple(values) => {
                serde_json::Value::Array(values.iter().map(|v| v.json(store)).collect())
            }
            Self::Map(fields) | Self::Struct(fields) => serde_json::Value::Object(
                fields
                    .iter()
                    .map(|(k, v)| (k.clone(), v.json(store)))
                    .collect(),
            ),
        }
    }
}

pub(crate) fn alloc_json<'v>(
    value: &serde_json::Value,
    heap: Heap<'v>,
    structs: bool,
) -> Value<'v> {
    match value {
        serde_json::Value::Null => Value::new_none(),
        serde_json::Value::Bool(v) => heap.alloc(*v),
        serde_json::Value::String(v) => heap.alloc(v.as_str()),
        serde_json::Value::Number(v) => {
            if let Some(v) = v.as_i64() {
                heap.alloc(v)
            } else if let Some(v) = v.as_u64() {
                heap.alloc(v)
            } else {
                heap.alloc(v.as_f64().expect("JSON number"))
            }
        }
        serde_json::Value::Array(values) => heap.alloc(
            values
                .iter()
                .map(|v| alloc_json(v, heap, structs))
                .collect::<Vec<_>>(),
        ),
        serde_json::Value::Object(fields) if structs => heap.alloc(AllocStruct(
            fields
                .iter()
                .map(|(k, v)| (k.as_str(), alloc_json(v, heap, true))),
        )),
        serde_json::Value::Object(fields) => heap.alloc(AllocDict(
            fields
                .iter()
                .map(|(k, v)| (k.as_str(), alloc_json(v, heap, false))),
        )),
    }
}
