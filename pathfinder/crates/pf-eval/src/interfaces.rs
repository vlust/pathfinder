use std::{collections::BTreeMap, fmt};

use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use pf_graph::{Attributes, Binding, Domain};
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
    globals,
    values::{NetValue, PartValue, PortValue},
    Store,
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TypeSpec {
    Net(Domain),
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
}

impl IoValue {
    pub fn alloc<'v>(&self, heap: Heap<'v>) -> Value<'v> {
        match self {
            Self::Net(net) => heap.alloc(net.clone()),
            Self::Bundle(bundle) => heap.alloc(bundle.clone()),
            Self::Array(values) => {
                heap.alloc(values.iter().map(|v| v.alloc(heap)).collect::<Vec<_>>())
            }
        }
    }

    pub fn binding(&self) -> Binding {
        match self {
            Self::Net(net) => Binding::Ref(net.id.clone()),
            Self::Bundle(bundle) => Binding::Ref(bundle.id.clone()),
            Self::Array(values) => Binding::Array(values.iter().map(Self::binding).collect()),
        }
    }

    pub fn nets(&self) -> Vec<String> {
        match self {
            Self::Net(net) => vec![net.id.clone()],
            Self::Bundle(bundle) => bundle.fields.values().flat_map(Self::nets).collect(),
            Self::Array(values) => values.iter().flat_map(Self::nets).collect(),
        }
    }

    pub fn from_value(value: Value) -> anyhow::Result<Self> {
        if let Some(net) = value.downcast_ref::<NetValue>() {
            return Ok(Self::Net(net.clone()));
        }
        // A port connects at its net: passing `x.a` is connecting to x's pin a.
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
        for (name, native) in globals.iter() {
            if value.ptr_eq(native.to_value()) {
                return match name {
                    "Net" => Ok(Self::Net(Domain::Electrical)),
                    "Line" => Ok(Self::Net(Domain::Fluidic)),
                    "str" | "int" | "float" | "bool" | "list" | "dict" | "mm" | "mm2" | "awg"
                    | "bar" | "DN" | "Interface" | "Part" => Ok(Self::Scalar(name.into())),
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
            }),
            Self::Array(element, len) => heap.alloc(ArrayType {
                element: *element.clone(),
                len: *len,
            }),
            Self::Net(domain) => global(
                globals,
                if *domain == Domain::Electrical {
                    "Net"
                } else {
                    "Line"
                },
            ),
            Self::Scalar(name) => global(globals, name),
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
            (Self::Net(domain), IoValue::Net(net)) => *domain == net.domain,
            (Self::Interface(expected), IoValue::Bundle(bundle)) => **expected == bundle.spec,
            (Self::Array(element, len), IoValue::Array(values)) => {
                values.len() == *len && values.iter().all(|v| element.matches_io(v))
            }
            _ => false,
        }
    }

    pub fn label(&self, store: &Store) -> String {
        match self {
            Self::Net(Domain::Electrical) => "Net".into(),
            Self::Net(Domain::Fluidic) => "Line".into(),
            Self::Scalar(name) => name.clone(),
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

fn global<'v>(globals: &Globals, name: &str) -> Value<'v> {
    globals
        .iter()
        .find(|(n, _)| *n == name)
        .expect("only registered type names are stored")
        .1
        .to_value()
}

#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct BundleValue {
    pub id: String,
    #[allocative(skip)]
    pub spec: InterfaceSpec,
    #[allocative(skip)]
    pub fields: BTreeMap<String, IoValue>,
}
starlark_simple_value!(BundleValue);
impl fmt::Display for BundleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bundle({})", self.id)
    }
}
#[starlark_value(type = "bundle")]
impl<'v> StarlarkValue<'v> for BundleValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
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
        Ok(other
            .downcast_ref::<Self>()
            .is_some_and(|other| self.id == other.id))
    }
}

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct InterfaceValue {
    #[allocative(skip)]
    pub spec: InterfaceSpec,
}
starlark_simple_value!(InterfaceValue);
impl fmt::Display for InterfaceValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "interface({})", self.spec.key)
    }
}
#[starlark_value(type = "interface")]
impl<'v> StarlarkValue<'v> for InterfaceValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        if name == "fields" {
            return Some(heap.alloc(self.spec.field_order.clone()));
        }
        self.spec.attrs.get(name).map(|v| alloc_json(v, heap, true))
    }
    fn dir_attr(&self) -> Vec<String> {
        std::iter::once("fields".into())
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
            let positions = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .collect::<Vec<_>>();
            ensure!(
                positions.len() <= 1,
                "interface construction accepts at most one positional bundle name"
            );
            let name = positions
                .first()
                .map(|v| {
                    v.unpack_str()
                        .ok_or_else(|| anyhow!("bundle name must be a string"))
                })
                .transpose()?;
            let mut fields = BTreeMap::new();
            for (key, value) in args.names_map().map_err(|e| e.into_anyhow())? {
                fields.insert(key.as_str().to_owned(), IoValue::from_value(value)?);
            }
            let store = globals::store(eval)?;
            store.require_instance()?;
            let name = name
                .map(globals::implicit_name)
                .unwrap_or_else(|| store.next_bundle_name());
            store.construct_bundle(&self.spec, &name, fields)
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
    Part(Attributes),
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
        if let Some(part) = value.downcast_ref::<PartValue>() {
            return Ok(Self::Part(part.attrs.clone()));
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
        Ok(Self::Json(globals::metadata(value, depth)?))
    }

    pub fn alloc<'v>(&self, heap: Heap<'v>, globals: &Globals) -> Value<'v> {
        match self {
            Self::Json(value) => alloc_json(value, heap, false),
            Self::Type(ty) => ty.alloc(heap, globals),
            Self::Io(io) => io.alloc(heap),
            Self::Part(attrs) => heap.alloc(PartValue {
                attrs: attrs.clone(),
            }),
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
            Self::Io(value) => serde_json::to_value(value.binding()).expect("binding serializes"),
            Self::Part(attrs) => serde_json::to_value(attrs).expect("attributes serialize"),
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

fn alloc_json<'v>(value: &serde_json::Value, heap: Heap<'v>, structs: bool) -> Value<'v> {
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
