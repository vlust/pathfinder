use pf_graph::Design;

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
