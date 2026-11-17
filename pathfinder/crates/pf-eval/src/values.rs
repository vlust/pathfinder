use std::{collections::BTreeMap, fmt};

use allocative::Allocative;
use anyhow::anyhow;
use starlark::{
    eval::{Arguments, Evaluator},
    starlark_simple_value,
    values::{
        starlark_value, Heap, NoSerialize, ProvidesStaticType, StarlarkPagablePanic, StarlarkValue,
        Value, ValueLike,
    },
};

use crate::globals;

// These immutable handles contain no Starlark heap references. Heap paging is
// not enabled by this embedding; the design is exported through the IR instead.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct NetValue {
    pub id: String,
    pub domain: String,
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
        match attribute {
            "domain" => Some(heap.alloc(self.domain.as_str())),
            "id" => Some(heap.alloc(self.id.as_str())),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["domain".into(), "id".into()]
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

/// The nets of one domain, as a type and as a constructor: `net("electrical")`
/// is what std calls `Net`. As a type it declares an io, an interface field
/// or a port; called, it makes a net in the module being evaluated, named by
/// its argument or by the top-level variable it is assigned to.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct NetType {
    pub domain: String,
    /// What a net of this type carries: `net("electrical", netclass = "dc24v")`.
    pub class: Option<String>,
}
starlark_simple_value!(NetType);

impl fmt::Display for NetType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.class {
            Some(class) => write!(f, "net({:?}, netclass = {class:?})", self.domain),
            None => write!(f, "net({:?})", self.domain),
        }
    }
}

#[starlark_value(type = "net_type")]
impl<'v> StarlarkValue<'v> for NetType {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "domain" => Some(heap.alloc(self.domain.as_str())),
            "netclass" => Some(match &self.class {
                Some(class) => heap.alloc(class.as_str()),
                None => Value::new_none(),
            }),
            _ => None,
        }
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }

    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let result = (|| -> anyhow::Result<NetValue> {
            args.no_named_args().map_err(|e| e.into_anyhow())?;
            let positions: Vec<_> = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .collect();
            anyhow::ensure!(positions.len() <= 1, "a net takes at most a name");
            let net = globals::net(&self.domain, positions.first().copied(), eval)?;
            if let Some(class) = &self.class {
                globals::classify(&net, class, eval)?;
            }
            Ok(net)
        })();
        result
            .map(|net| eval.heap().alloc(net))
            .map_err(starlark::Error::new_other)
    }
}

/// One port of a component: a pin in the electrical domain, a port in the
/// fluidic one. A port is wherever a net is wanted, because a connection is
/// made at a port.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct PortValue {
    pub id: String,
    pub component: String,
    pub name: String,
    pub net: NetValue,
}
starlark_simple_value!(PortValue);

impl fmt::Display for PortValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "port({})", self.id)
    }
}

#[starlark_value(type = "port")]
impl<'v> StarlarkValue<'v> for PortValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "net" => Some(heap.alloc(self.net.clone())),
            "domain" => Some(heap.alloc(self.net.domain.as_str())),
            "name" => Some(heap.alloc(self.name.as_str())),
            "component" => Some(heap.alloc(self.component.as_str())),
            "id" => Some(heap.alloc(self.id.as_str())),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        ["net", "domain", "name", "component", "id"]
            .map(str::to_owned)
            .to_vec()
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other
            .downcast_ref::<Self>()
            .is_some_and(|other| other.id == self.id))
    }
}

/// One connection as a sheet holds it: its id, and the net it builds.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct ConnectionValue {
    pub id: String,
    pub net: NetValue,
}
starlark_simple_value!(ConnectionValue);

impl fmt::Display for ConnectionValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "connection({})", self.id)
    }
}

#[starlark_value(type = "connection")]
impl<'v> StarlarkValue<'v> for ConnectionValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "id" => Some(heap.alloc(self.id.as_str())),
            "net" => Some(heap.alloc(self.net.clone())),
            "a" | "b" => Some(heap.alloc(ConnectionEndValue {
                id: format!("{}#{attribute}", self.id),
            })),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        ["id", "net", "a", "b"].map(str::to_owned).to_vec()
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other
            .downcast_ref::<Self>()
            .is_some_and(|other| other.id == self.id))
    }
}

/// One end of a connection, `w1.a`: what a termination names when it names
/// an end itself. Its id is the connection's, `#`, and the end.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct ConnectionEndValue {
    pub id: String,
}
starlark_simple_value!(ConnectionEndValue);

impl fmt::Display for ConnectionEndValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "end({})", self.id)
    }
}

#[starlark_value(type = "connection_end")]
impl<'v> StarlarkValue<'v> for ConnectionEndValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        (attribute == "id").then(|| heap.alloc(self.id.as_str()))
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["id".into()]
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

/// The ports of one component whose physical names share a prefix: `x.face`
/// for ports `face.1` and `face.2`. A group is a set of ports, keyed by what
/// follows the prefix, never a new object in the design.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct PortGroupValue {
    pub component: String,
    pub prefix: String,
    #[allocative(skip)]
    pub ports: BTreeMap<String, PortValue>,
}
starlark_simple_value!(PortGroupValue);

impl fmt::Display for PortGroupValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ports({}:{}.*)", self.component, self.prefix)
    }
}

#[starlark_value(type = "port_group")]
impl<'v> StarlarkValue<'v> for PortGroupValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        self.ports
            .get(attribute)
            .map(|port| heap.alloc(port.clone()))
    }

    fn dir_attr(&self) -> Vec<String> {
        self.ports.keys().cloned().collect()
    }

    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let key = index.unpack_str().ok_or_else(|| {
            starlark::Error::new_other(anyhow!("port designation must be a string"))
        })?;
        self.get_attr(key, heap).ok_or_else(|| {
            starlark::Error::new_other(anyhow!("{}: no port {}.{key}", self.component, self.prefix))
        })
    }

    fn length(&self) -> starlark::Result<i32> {
        Ok(self.ports.len() as i32)
    }
}

#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ComponentValue {
    pub path: String,
    pub pins: BTreeMap<String, PortValue>,
    // Source-level names are views of the same physical ports, never new ports.
    /// How a sheet reaches ports by another name: one port, or several
    /// one net goes on. Views of the same ports, never new ones.
    pub parameters: BTreeMap<String, Vec<String>>,
}
starlark_simple_value!(ComponentValue);

impl fmt::Display for ComponentValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "component({})", self.path)
    }
}

impl ComponentValue {
    /// The ports named `prefix.<rest>`, keyed by `<rest>`.
    pub fn group(&self, prefix: &str) -> Option<PortGroupValue> {
        let lead = format!("{prefix}.");
        let ports: BTreeMap<_, _> = self
            .pins
            .iter()
            .filter_map(|(name, port)| {
                name.strip_prefix(&lead)
                    .map(|rest| (rest.to_owned(), port.clone()))
            })
            .collect();
        (!ports.is_empty()).then(|| PortGroupValue {
            component: self.path.clone(),
            prefix: prefix.to_owned(),
            ports,
        })
    }
}

#[starlark_value(type = "component")]
impl<'v> StarlarkValue<'v> for ComponentValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match self.parameters.get(attribute).map(Vec::as_slice) {
            Some([one]) => return self.pins.get(one).map(|port| heap.alloc(port.clone())),
            Some(several) => {
                return Some(
                    heap.alloc(ParameterValue {
                        component: self.path.clone(),
                        name: attribute.to_owned(),
                        ports: several
                            .iter()
                            .filter_map(|marking| self.pins.get(marking).cloned())
                            .collect(),
                    }),
                )
            }
            None => {}
        }
        if let Some(port) = self.pins.get(attribute) {
            return Some(heap.alloc(port.clone()));
        }
        self.group(attribute).map(|group| heap.alloc(group))
    }

    fn dir_attr(&self) -> Vec<String> {
        self.pins
            .keys()
            .chain(self.parameters.keys())
            .cloned()
            .collect()
    }

    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let pin = index
            .unpack_str()
            .ok_or_else(|| starlark::Error::new_other(anyhow!("port name must be a string")))?;
        self.get_attr(pin, heap)
            .ok_or_else(|| starlark::Error::new_other(anyhow!("{}: unknown port {pin}", self.path)))
    }
}

/// A parameter of a component that reaches several ports one net goes on,
/// `x.p` for a distribution block's clamps. Where a net is wanted it is
/// their net; as a conductor's end it is one of them with no conductor yet.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct ParameterValue {
    pub component: String,
    pub name: String,
    pub ports: Vec<PortValue>,
}
starlark_simple_value!(ParameterValue);

impl fmt::Display for ParameterValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "parameter({}.{})", self.component, self.name)
    }
}

#[starlark_value(type = "parameter")]
impl<'v> StarlarkValue<'v> for ParameterValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "net" => self.ports.first().map(|port| heap.alloc(port.net.clone())),
            "component" => Some(heap.alloc(self.component.as_str())),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["net".into(), "component".into()]
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<Self>() == Some(self))
    }
}

/// A port left open on purpose. Given for a port, it makes the fresh net the
/// port would get anyway and records that nobody forgot it. Its domain is the
/// port's; a hand-written component with no declared domains says which.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct NotConnectedValue {
    pub domain: Option<String>,
}
starlark_simple_value!(NotConnectedValue);

impl fmt::Display for NotConnectedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NotConnected()")
    }
}

#[starlark_value(type = "not_connected")]
impl<'v> StarlarkValue<'v> for NotConnectedValue {}
