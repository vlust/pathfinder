pub mod lsp;
use pf_assemblies::{aspect, mates, unverified, AspectError, Assembly, Finding, Mate, Part};
use pf_eval::Diagnostic;
use pf_ir::{Boundary, Design, InstanceKind, IrError, Node, Port};
use serde::Serialize;
use std::collections::BTreeMap;

/// What every consumer derives from a design, written beside the records so
/// that a viewer which cannot run a derivation still has its answer. It is
/// recomputed on every build and ignored when a saved design is loaded, so it
/// can never become input that contradicts the records it came from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Derived {
    /// Ports joined transitively through nets.
    pub nodes: Vec<Node>,
    /// Where each module's io is reached, inside and outside.
    pub boundaries: Vec<Boundary>,
    /// Mated connector pairs, as the wiring has them.
    pub mates: Vec<Mate>,
    /// What every check engine present concluded. With none present, that is
    /// each stated requirement, reported as not verified.
    pub findings: Vec<Finding>,
    /// What the sheets warned about while they evaluated.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}

/// A build's one output: the design and what was derived from it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Built {
    #[serde(flatten)]
    pub design: Design,
    pub derived: Derived,
}

#[derive(Debug)]
pub enum BuildError {
    Ir(IrError),
    Aspect(AspectError),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Ir(error) => error.fmt(f),
            BuildError::Aspect(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for BuildError {}

/// Check a design against the kernel's invariants and derive everything a
/// consumer reads from it. An evaluated design and a loaded one take this
/// same path.
pub fn derive(mut design: Design, diagnostics: Vec<Diagnostic>) -> Result<Built, BuildError> {
    design.canonicalize();
    let pf_ir::Derived { nodes, boundaries } = design.derive().map_err(BuildError::Ir)?;
    pf_assemblies::check(&design).map_err(BuildError::Aspect)?;
    let derived = Derived {
        nodes,
        boundaries,
        mates: mates(&design).map_err(BuildError::Aspect)?,
        findings: unverified(&design, &[]).map_err(BuildError::Aspect)?,
        diagnostics,
    };
    Ok(Built { design, derived })
}

/// Flat connectivity, including isolated nets, in one domain.
pub fn netlist<'a>(built: &'a Built, domain: &str) -> Vec<&'a Node> {
    built
        .derived
        .nodes
        .iter()
        .filter(|node| node.domain == domain)
        .collect()
}

fn part(instance: &pf_ir::Instance) -> Option<Part> {
    aspect::<Part>(instance, "part").ok().flatten()
}

/// Material lengths explicitly authored on purchased instances: a cable, a
/// wire, a tube, a sleeve. A cable is cut once, so its cores, which repeat
/// its length, are not rows of their own; no assembly allowance is inferred.
pub fn cutlist(built: &Built) -> serde_json::Value {
    let rows: Vec<_> = built
        .design
        .instances
        .iter()
        .filter_map(|instance| {
            let length = instance.attributes.get("length")?;
            let part = part(instance)?;
            Some(serde_json::json!({
                "instance": instance.path,
                "part": part,
                "length": length
            }))
        })
        .collect();
    serde_json::json!(rows)
}

/// Direct connection requirements, not transitive node membership or a cut list.
/// Keep fan-outs explicit: a shared net does not specify a wire routing topology.
pub fn connections(built: &Built) -> serde_json::Value {
    use serde_json::json;
    let design = &built.design;
    let endpoint = |port: &Port| {
        json!({
            "port": port.id, "instance": port.instance, "pin": port.name
        })
    };
    let index = design.index();
    let component = |path: &str| index.is(path, InstanceKind::Component);
    let connections: Vec<_> = design.nets.iter()
        .filter(|net| net.domain == "electrical" && !component(&net.owner))
        .map(|net| {
            let endpoints: Vec<_> = design.ports.iter().filter(|port| port.net == net.id).map(&endpoint).collect();
            json!({"net": net.id, "circuit": net.name,
                "status": match endpoints.len() { 0 | 1 => "unconnected", 2 => "point_to_point", _ => "junction_requires_routing" },
                "endpoints": endpoints})
        }).collect();
    // A conductor is a component with a length whose own net joins its two
    // ends: a core, a screen, a wire. The net names both ports, so each end
    // is exact.
    let ports: BTreeMap<&str, &Port> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    let conductors: Vec<_> = design
        .nets
        .iter()
        .filter(|net| net.domain == "electrical" && net.ports.len() == 2 && component(&net.owner))
        .filter_map(|net| {
            let owner = index.instance(&net.owner)?;
            owner.attributes.get("length")?;
            Some(
                json!({"net": net.id, "component": owner.path, "type": owner.ty,
                "a": endpoint(ports[net.ports[0].as_str()]),
                "b": endpoint(ports[net.ports[1].as_str()]), "attributes": owner.attributes}),
            )
        })
        .collect();
    json!({"connections": connections, "conductors": conductors})
}

/// Count each instance's part once under its nearest assembly (or the root).
/// Full part metadata is the grouping key, preserving distinct generic specs.
pub fn bom(built: &Built) -> serde_json::Value {
    let design = &built.design;
    let instances: BTreeMap<_, _> = design
        .instances
        .iter()
        .map(|i| (i.path.as_str(), i))
        .collect();
    let assembly = |instance: &pf_ir::Instance| {
        aspect::<Assembly>(instance, "assembly")
            .ok()
            .flatten()
            .is_some()
    };
    let mut groups: BTreeMap<&str, BTreeMap<String, Vec<&str>>> = BTreeMap::new();
    for instance in &design.instances {
        if assembly(instance) {
            groups.entry(&instance.path).or_default();
        }
        let Some(part) = part(instance) else {
            continue;
        };
        let mut owner = instance;
        while !assembly(owner) {
            let Some(parent) = &owner.parent else {
                break;
            };
            owner = instances[parent.as_str()];
        }
        groups
            .entry(&owner.path)
            .or_default()
            .entry(serde_json::to_string(&part).expect("JSON part metadata"))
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
                        let length = instances[path].attributes.get("length")?;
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
const ASSEMBLY: &str = include_str!("../../../viewer/assembly.js");
const VALIDATION: &str = include_str!("../../../viewer/validation.js");
const BOM: &str = include_str!("../../../viewer/bom.js");
const ELK_LICENSE: &str = include_str!("../../../viewer/ELK-LICENSE.md");
const ELK: &str = include_str!("../../../viewer/elk.bundled.js");

/// Inline data as inert JSON, escaping HTML raw-text terminators. No network
/// access or file fetches are needed when the generated page opens from disk.
pub fn render_html(design: &Built) -> Result<String, serde_json::Error> {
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
    design: &Built,
    previous: Option<&Built>,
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
        ("__PF_ASSEMBLY_JS__", ASSEMBLY),
        ("__PF_BOM_JS__", BOM),
        ("__PF_VALIDATION_JS__", VALIDATION),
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
