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

/// Material lengths explicitly authored on component instances. Core lengths
/// are not summed into cable cut length, and no assembly allowance is inferred.
///
/// Where an assembly's layout routes an instance, the run it has to make is
/// reported beside the cut as a separate quantity. A cut is what someone
/// orders and a route is what the harness has to cross; neither is derived
/// from the other, and a route with an unmeasured section states its sections
/// without a total rather than completing the sum from the drawing.
pub fn cutlist(design: &Design) -> serde_json::Value {
    let rows: Vec<_> = design.instances.iter().filter(|instance| instance.kind == pf_graph::InstanceKind::Component)
        .filter_map(|instance| {
            let length = instance.properties.get("attributes").and_then(|attributes| attributes.get("length"))
                .or_else(|| instance.properties.get("length"))?;
            let mut row = serde_json::json!({"instance": instance.path, "part": instance.part, "length": length});
            if let Some(route) = route(design, &instance.path) {
                row["route"] = route;
            }
            Some(row)
        }).collect();
    serde_json::json!(rows)
}

/// The run one instance makes through the layout of whichever assembly routes
/// it, named section by section.
fn route(design: &Design, path: &str) -> Option<serde_json::Value> {
    for assembly in &design.instances {
        let Some(layout) = &assembly.layout else {
            continue;
        };
        let sections: Vec<&pf_graph::RouteSection> = layout
            .sections
            .iter()
            .filter(|section| section.carries.iter().any(|id| id == path))
            .collect();
        if sections.is_empty() {
            continue;
        }
        let ids: Vec<&str> = sections.iter().map(|section| section.id.as_str()).collect();
        let measured: Option<f64> = sections
            .iter()
            .map(|section| section.length.as_ref().map(|length| length.value))
            .sum();
        return Some(serde_json::json!({
            "assembly": assembly.path,
            "sections": ids,
            "length": measured.map(|value| serde_json::json!({"value": value, "unit": layout.units})),
        }));
    }
    None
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
        .filter(|segment| matches!(segment.kind.as_str(), "core" | "wire" | "shield" | "drain"))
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
                let items: Vec<_> = parts.into_iter().map(|(part, mut paths)| {
                    paths.sort();
                    let mut item = serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(&part).unwrap(),
                        "quantity": paths.len(), "instances": paths});
                    let lengths: Option<Vec<f64>> = paths.iter().map(|path| {
                        let properties = &instances[path].properties;
                        let length = properties.get("attributes").and_then(|attrs| attrs.get("length"))
                            .or_else(|| properties.get("length"))?;
                        (length.get("unit")?.as_str()? == "mm").then(|| length.get("value")?.as_f64()).flatten()
                    }).collect();
                    if let Some(lengths) = lengths {
                        item["total_length"] = serde_json::json!({"value": lengths.iter().sum::<f64>(), "unit": "mm"});
                    }
                    item
                }).collect();
                serde_json::json!({"assembly": assembly, "items": items})
            })
            .collect(),
    )
}

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
const APP: &str = include_str!("../../../viewer/app.js");
const MODEL: &str = include_str!("../../../viewer/model.js");
const UI: &str = include_str!("../../../viewer/ui.js");
const INSPECTOR: &str = include_str!("../../../viewer/inspector.js");
const SCHEMATIC: &str = include_str!("../../../viewer/schematic.js");
const LOOM: &str = include_str!("../../../viewer/loom.js");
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
        ("__PF_UI_JS__", UI),
        ("__PF_INSPECTOR_JS__", INSPECTOR),
        ("__PF_SCHEMATIC_JS__", SCHEMATIC),
        ("__PF_LOOM_JS__", LOOM),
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
