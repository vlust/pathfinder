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

/// Direct connection requirements, not transitive node membership or a cut list.
/// Keep fan-outs explicit: a shared net does not specify a wire routing topology.
pub fn connections(design: &Design) -> serde_json::Value {
    use pf_graph::Domain;
    use serde_json::json;
    let endpoint = |port: &pf_graph::Port| {
        json!({
            "port": port.id, "instance": port.instance, "pin": port.name
        })
    };
    let connections: Vec<_> = design.nets.iter().filter(|net| net.domain == Domain::Electrical)
        .map(|net| {
            let endpoints: Vec<_> = design.ports.iter().filter(|port| port.net == net.id).map(&endpoint).collect();
            json!({"net": net.id, "circuit": net.name,
                "status": match endpoints.len() { 0 | 1 => "unconnected", 2 => "point_to_point", _ => "junction_requires_routing" },
                "endpoints": endpoints})
        }).collect();
    let conductors: Vec<_> = design
        .segments
        .iter()
        .filter(|segment| matches!(segment.kind.as_str(), "core" | "wire"))
        .filter(|segment| {
            design
                .nets
                .iter()
                .any(|net| net.id == segment.a && net.domain == Domain::Electrical)
        })
        .map(|segment| {
            let ends = |net: &str| {
                design
                    .ports
                    .iter()
                    .filter(|port| port.instance == segment.owner && port.net == net)
                    .map(&endpoint)
                    .collect::<Vec<_>>()
            };
            json!({"segment": segment.id, "owner": segment.owner, "kind": segment.kind,
                "a": ends(&segment.a), "b": ends(&segment.b), "attributes": segment.attrs})
        })
        .collect();
    json!({"connections": connections, "conductors": conductors})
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
const MODEL: &str = include_str!("../../../viewer/model.js");
const ELK_LICENSE: &str = include_str!("../../../viewer/ELK-LICENSE.md");
const ELK: &str = include_str!("../../../viewer/elk.bundled.js");

/// Inline data as inert JSON, escaping HTML raw-text terminators. No network
/// access or file fetches are needed when the generated page opens from disk.
pub fn render_html(design: &Design) -> Result<String, serde_json::Error> {
    render_html_against(design, None)
}

fn inline_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    Ok(serde_json::to_string(value)?
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

pub fn render_html_against(
    design: &Design,
    previous: Option<&Design>,
) -> Result<String, serde_json::Error> {
    // Replace template tokens in a single pass: authored token-like text must
    // never be interpreted as a second template substitution.
    let json = inline_json(design)?;
    let comparison = inline_json(&previous)?;
    let replacements = [
        ("__PF_DESIGN_JSON__", json.as_str()),
        ("__PF_PREVIOUS_JSON__", comparison.as_str()),
        ("__PF_ELK_JS__", ELK),
        ("__PF_ELK_LICENSE__", ELK_LICENSE),
        ("__PF_MODEL_JS__", MODEL),
        ("__PF_APP_JS__", APP),
    ];
    Ok(TEMPLATE
        .split_inclusive('\n')
        .map(|line| {
            for (token, value) in replacements {
                if line.contains(token) {
                    return line.replacen(token, value, 1);
                }
            }
            line.to_owned()
        })
        .collect())
}
