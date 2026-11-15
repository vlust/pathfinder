//! The built file a person opens: one self-contained page, the viewer with
//! the build inlined, that needs no network and no file beside it.
use crate::Built;

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
const APP: &str = include_str!("../../../viewer/app.js");
const MODEL: &str = include_str!("../../../viewer/model.js");
const UI: &str = include_str!("../../../viewer/ui.js");
const INSPECTOR: &str = include_str!("../../../viewer/inspector.js");
const SCHEMATIC: &str = include_str!("../../../viewer/schematic.js");
const LOOM: &str = include_str!("../../../viewer/loom.js");
const LAYOUT: &str = include_str!("../../../viewer/layout.js");
const PANEL: &str = include_str!("../../../viewer/panel.js");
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
        ("__PF_PANEL_JS__", PANEL),
        ("__PF_LAYOUT_JS__", LAYOUT),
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
