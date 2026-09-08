use std::{collections::BTreeMap, fmt};

use allocative::Allocative;
use anyhow::anyhow;
use pf_graph::{Attributes, Domain, Representation, Symbol};
use starlark::{
    eval::{Arguments, Evaluator},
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
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        (attribute == "domain").then(|| {
            heap.alloc(match self.domain {
                Domain::Electrical => "electrical",
                Domain::Fluidic => "fluidic",
            })
        })
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ComponentValue {
    pub path: String,
    pub pins: BTreeMap<String, NetValue>,
    // Source-level names are views of the same physical ports, never new ports.
    pub pin_aliases: BTreeMap<String, String>,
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
        let physical = self
            .pin_aliases
            .get(attribute)
            .map(String::as_str)
            .unwrap_or(attribute);
        self.pins.get(physical).map(|net| heap.alloc(net.clone()))
    }

    fn dir_attr(&self) -> Vec<String> {
        self.pins
            .keys()
            .chain(self.pin_aliases.keys())
            .cloned()
            .collect()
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

/// A symbol definition together with the anchor bindings chosen where it is
/// used. Calling a symbol binds anchors to contacts: `Valve(A1 = "coil_p")`
/// says the A1 anchor reaches the pin named `coil_p`. Unbound anchors reach
/// the contact that already carries their own name.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct SymbolValue {
    #[allocative(skip)]
    pub symbol: Symbol,
    #[allocative(skip)]
    pub anchors: BTreeMap<String, String>,
}
starlark_simple_value!(SymbolValue);

impl fmt::Display for SymbolValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "symbol({})", self.symbol.id)
    }
}

/// A physical view definition. Unlike a symbol it carries no per-instance
/// binding: its regions name contacts the defining type already declares, so
/// there is nothing left for a use site to rebind.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct RepresentationValue {
    #[allocative(skip)]
    pub view: Representation,
}
starlark_simple_value!(RepresentationValue);

impl fmt::Display for RepresentationValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "representation({})", self.view.id)
    }
}

#[starlark_value(type = "representation")]
impl<'v> StarlarkValue<'v> for RepresentationValue {}

#[starlark_value(type = "symbol")]
impl<'v> StarlarkValue<'v> for SymbolValue {
    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        args.no_positional_args(eval.heap())?;
        let result = (|| -> anyhow::Result<SymbolValue> {
            let mut anchors = self.anchors.clone();
            for (key, value) in args.names_map().map_err(|e| e.into_anyhow())? {
                let anchor = key.as_str();
                if !self.symbol.anchors.contains_key(anchor) {
                    return Err(anyhow!(
                        "{} has no anchor {anchor:?}; it declares {}",
                        self.symbol.id,
                        self.symbol
                            .anchors
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                let contact = value
                    .unpack_str()
                    .ok_or_else(|| anyhow!("anchor {anchor:?} must be bound to a contact name"))?;
                anchors.insert(anchor.to_owned(), contact.to_owned());
            }
            Ok(SymbolValue {
                symbol: self.symbol.clone(),
                anchors,
            })
        })();
        result
            .map(|v| eval.heap().alloc(v))
            .map_err(starlark::Error::new_other)
    }
}
