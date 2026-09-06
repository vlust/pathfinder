use pf_graph::Design;
use std::collections::BTreeMap;

/// Flat connectivity, including isolated nets, from a validated canonical graph.
pub fn netlist(design: &Design, domain: pf_graph::Domain) -> Vec<&pf_graph::Node> {
    design
        .nodes
        .iter()
        .filter(|node| node.domain == domain)
        .collect()
}

/// Count each instance Part once under its nearest assembly (or the root).
/// Full part metadata is the grouping key, preserving distinct generic specs.
pub fn bom(design: &Design) -> serde_json::Value {
    let instances: BTreeMap<_, _> = design
        .instances
        .iter()
        .map(|i| (i.path.as_str(), i))
        .collect();
    let mut groups: BTreeMap<&str, BTreeMap<String, Vec<&str>>> = BTreeMap::new();
    for instance in &design.instances {
        if instance.assembly.is_some() {
            groups.entry(&instance.path).or_default();
        }
        let Some(part) = &instance.part else {
            continue;
        };
        let mut owner = instance;
        while owner.assembly.is_none() {
            let Some(parent) = &owner.parent else {
                break;
            };
            owner = instances[parent.as_str()];
        }
        groups
            .entry(&owner.path)
            .or_default()
            .entry(serde_json::to_string(part).expect("JSON part metadata"))
            .or_default()
            .push(&instance.path);
    }
    serde_json::Value::Array(
        groups
            .into_iter()
            .map(|(assembly, parts)| {
                let items: Vec<_> = parts.into_iter().map(|(part, mut instances)| {
            instances.sort();
            serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(&part).unwrap(),
                "quantity": instances.len(), "instances": instances})
        }).collect();
                serde_json::json!({"assembly": assembly, "items": items})
            })
            .collect(),
    )
}

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
const APP: &str = include_str!("../../../viewer/app.js");

/// Inline data as inert JSON, escaping HTML raw-text terminators. No network
/// access or file fetches are needed when the generated page opens from disk.
pub fn render_html(design: &Design) -> Result<String, serde_json::Error> {
    let json = serde_json::to_string(design)?
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    // Insert data last so marker-like strings inside authored data stay literal.
    Ok(TEMPLATE
        .replace("__PF_APP_JS__", APP)
        .replace("__PF_DESIGN_JSON__", &json))
}
