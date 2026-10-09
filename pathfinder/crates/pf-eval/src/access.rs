//! `expose`: where a module's io is physically reached. The call names actual
//! ports (or a child module that already declared them) and is resolved into
//! access records right away; the graph owns the rules, so saved designs obey
//! the same ones as evaluated source.
use anyhow::{anyhow, bail, ensure};
use pf_graph::{AccessRef, AccessTarget};
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module,
    values::{dict::DictRef, list::ListRef, none::NoneType, Value, ValueLike},
};
use std::collections::BTreeMap;

use crate::{
    globals,
    interfaces::IoValue,
    modules::ModuleValue,
    values::{ComponentValue, PortGroupValue, PortValue},
};

fn port<'v>(value: Value<'v>) -> anyhow::Result<&'v PortValue> {
    value.downcast_ref::<PortValue>().ok_or_else(|| {
        anyhow!(
            "access contacts must be ports such as X.face.1, got {}",
            value.get_type()
        )
    })
}

/// What `at =` names, as designation and port id pairs or a child module.
fn target(at: Option<Value>) -> anyhow::Result<AccessTarget> {
    let Some(at) = at.filter(|v| !v.is_none()) else {
        return Ok(AccessTarget::Generic);
    };
    let contacts = if let Some(module) = at.downcast_ref::<ModuleValue>() {
        return Ok(AccessTarget::Child(module.path.clone()));
    } else if let Some(group) = at.downcast_ref::<PortGroupValue>() {
        // A component's own group keeps its hardware identity: `X10.face`.
        return Ok(AccessTarget::Contacts {
            contacts: group
                .ports
                .iter()
                .map(|(label, port)| (label.clone(), port.id.clone()))
                .collect(),
            group: Some(AccessRef {
                instance: group.component.clone(),
                name: group.prefix.clone(),
            }),
        });
    } else if let Some(component) = at.downcast_ref::<ComponentValue>() {
        component
            .pins
            .iter()
            .map(|(label, port)| (label.clone(), port.id.clone()))
            .collect()
    } else if let Some(port) = at.downcast_ref::<PortValue>() {
        vec![(port.name.clone(), port.id.clone())]
    } else if let Some(list) = ListRef::from_value(at) {
        list.iter()
            .map(|v| port(v).map(|p| (p.name.clone(), p.id.clone())))
            .collect::<anyhow::Result<_>>()?
    } else if let Some(dict) = DictRef::from_value(at) {
        dict.iter()
            .map(|(k, v)| {
                let label = k
                    .unpack_str()
                    .ok_or_else(|| anyhow!("access contact designations must be strings"))?;
                Ok((label.to_owned(), port(v)?.id.clone()))
            })
            .collect::<anyhow::Result<_>>()?
    } else {
        bail!(
            "at must be a port, a port group, a component, a list or dict of ports, or a child module; got {}",
            at.get_type()
        )
    };
    Ok(AccessTarget::Contacts {
        contacts,
        group: None,
    })
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Declare where this module's io is physically reached. `io` is the io
    /// handle or its name. `at` is the contacts behind it: ports, a port group
    /// such as `X.face`, a component, a dict of designation to port, or a child
    /// module whose own access carries this io. Without `at` the io is
    /// reachable but no hardware is named. `pins` maps io fields to contact
    /// designations and may expose a subset. `kind` is library vocabulary
    /// (`connector`, `terminals`, `leads`, `entry`, ...); a re-export keeps
    /// the child's kind unless it is given.
    fn expose<'v>(
        io: Value<'v>,
        #[starlark(require = named)] at: Option<Value<'v>>,
        #[starlark(require = named)] kind: Option<&str>,
        #[starlark(require = named)] pins: Option<Value<'v>>,
        #[starlark(require = named)] name: Option<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let pins: BTreeMap<String, String> = match pins {
            Some(value) => serde_json::from_value(globals::metadata(value, 0)?)
                .map_err(|_| anyhow!("pins must be a dictionary of strings"))?,
            None => BTreeMap::new(),
        };
        let target = target(at)?;
        let mut state = store.state.borrow_mut();
        let io = match io.unpack_str() {
            Some(io) => io.to_owned(),
            None => {
                let binding = IoValue::from_value(io)
                    .map_err(|_| anyhow!("expose needs an io handle or io name"))?
                    .binding();
                let module = state.builder.current_instance();
                let names: Vec<_> = module
                    .io
                    .iter()
                    .filter(|(_, b)| **b == binding)
                    .map(|(name, _)| name.clone())
                    .collect();
                ensure!(
                    names.len() == 1,
                    "{} is not exactly one io of {}; pass the io name instead",
                    io,
                    module.path
                );
                names.into_iter().next().unwrap()
            }
        };
        state
            .builder
            .expose(name, &io, kind, &target, &pins)
            .map_err(|e| anyhow!("{e}"))?;
        Ok(NoneType)
    }
}
