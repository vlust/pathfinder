//! Small authoring declarations; the graph owns resolution and validation so
//! saved designs obey the same rules as evaluated source.
use anyhow::{anyhow, ensure};
use pf_graph::{EndpointGroup, EndpointKind, EndpointRef, Exposure};
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module,
    values::{none::NoneType, Value},
};
use std::collections::BTreeMap;

use crate::globals;

fn kind(value: &str) -> anyhow::Result<EndpointKind> {
    serde_json::from_value(serde_json::Value::String(value.into()))
        .map_err(|_| anyhow!("unknown endpoint kind {value:?}; expected interface, connector, terminals, leads, entry, pads, or port"))
}

fn strings(value: Value, label: &str) -> anyhow::Result<BTreeMap<String, String>> {
    let data = globals::metadata(value, 0)
        .map_err(|_| anyhow!("{label} must be a dictionary of strings"))?;
    serde_json::from_value(data).map_err(|_| anyhow!("{label} must be a dictionary of strings"))
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Declare a named physical contact group on this module. Contact values
    /// are module-relative component:pin references, not electrical nets.
    fn endpoint(
        name: &str,
        #[starlark(require = named)] contacts: Value,
        #[starlark(require = named, default = "interface")] kind: &str,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let endpoint_kind = self::kind(kind)?;
        let contacts = strings(contacts, "contacts")?;
        let mut state = store.state.borrow_mut();
        let instance = state.builder.current_instance_mut();
        ensure!(
            !instance.endpoints.contains_key(name),
            "endpoint {name:?} is already declared"
        );
        let contacts = contacts
            .into_iter()
            .map(|(label, port)| {
                ensure!(
                    port.contains(':') && !port.starts_with('/'),
                    "endpoint contact must be a relative component:pin reference"
                );
                Ok((label, format!("{}/{port}", instance.path)))
            })
            .collect::<anyhow::Result<_>>()?;
        instance.endpoints.insert(
            name.into(),
            EndpointGroup {
                kind: endpoint_kind,
                contacts,
            },
        );
        Ok(NoneType)
    }

    /// Expose existing module IO through an endpoint, or as an interface,
    /// entry, or lead group when no physical termination is specified.
    fn expose(
        io: &str,
        #[starlark(require = named)] at: Option<&str>,
        #[starlark(require = named)] kind: Option<&str>,
        #[starlark(require = named)] pins: Option<Value>,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        let endpoint_kind = kind.map(self::kind).transpose()?;
        let pins = pins
            .map(|v| strings(v, "pins"))
            .transpose()?
            .unwrap_or_default();
        let mut state = store.state.borrow_mut();
        let instance = state.builder.current_instance_mut();
        let at = at.map(|target| {
            // Colon disambiguates nested exposed IO selectors and instance
            // names containing dots; the common X10.face spelling stays short.
            let (path, name) = target
                .split_once(':')
                .or_else(|| target.rsplit_once('.'))
                .unwrap_or(("", target));
            EndpointRef {
                instance: if path.is_empty() {
                    instance.path.clone()
                } else {
                    format!("{}/{path}", instance.path)
                },
                name: name.into(),
            }
        });
        instance.exposures.push(Exposure {
            io: io.into(),
            at,
            kind: endpoint_kind,
            pins,
        });
        Ok(NoneType)
    }
}
