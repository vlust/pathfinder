use std::{collections::BTreeMap, fmt};

use allocative::Allocative;
use pf_graph::{Attributes, Domain};
use starlark::{
    starlark_simple_value,
    values::{
        starlark_value, Heap, NoSerialize, ProvidesStaticType, StarlarkPagablePanic, StarlarkValue,
        Value, ValueLike,
    },
};

// These immutable handles contain no Starlark heap references. Heap paging is
// not enabled by this embedding; graph data is exported through the IR instead.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct NetValue {
    pub id: String,
    #[allocative(skip)]
    pub domain: Domain,
}
starlark_simple_value!(NetValue);

impl fmt::Display for NetValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "net({})", self.id)
    }
}

#[starlark_value(type = "net")]
impl<'v> StarlarkValue<'v> for NetValue {
    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ComponentValue {
    pub path: String,
    pub pins: BTreeMap<String, NetValue>,
}
starlark_simple_value!(ComponentValue);

impl fmt::Display for ComponentValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "component({})", self.path)
    }
}

#[starlark_value(type = "component")]
impl<'v> StarlarkValue<'v> for ComponentValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        self.pins.get(attribute).map(|net| heap.alloc(net.clone()))
    }

    fn dir_attr(&self) -> Vec<String> {
        self.pins.keys().cloned().collect()
    }

    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let pin = index.unpack_str().ok_or_else(|| {
            starlark::Error::new_other(anyhow::anyhow!("pin name must be a string"))
        })?;
        self.get_attr(pin, heap).ok_or_else(|| {
            starlark::Error::new_other(anyhow::anyhow!("{}: unknown pin {pin}", self.path))
        })
    }
}

#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct PartValue {
    #[allocative(skip)]
    pub attrs: Attributes,
}
starlark_simple_value!(PartValue);

impl fmt::Display for PartValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Part({:?})", self.attrs)
    }
}

#[starlark_value(type = "part")]
impl<'v> StarlarkValue<'v> for PartValue {}

#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct SegmentValue {
    pub token: usize,
}
starlark_simple_value!(SegmentValue);

impl fmt::Display for SegmentValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "segment({})", self.token)
    }
}

#[starlark_value(type = "segment")]
impl<'v> StarlarkValue<'v> for SegmentValue {}
