//! The built file a person opens: one self-contained page, the viewer with
//! the build inlined, that needs no network and no file beside it.
use crate::Built;

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
// The viewer and the library explorer, each bundled into one script, and
// the look they share into one stylesheet, by `viewer/build.mjs`, which this
// crate's build script runs.
const VIEWER_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/viewer.css"));
const VIEWER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/viewer.js"));
const EXPLORER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/explorer.js"));
const ELK_LICENSE: &str = include_str!("../../../viewer/ELK-LICENSE.md");
// The viewer's two typefaces, vendored beside it under the SIL Open Font
// License 1.1 (viewer/fonts/LICENSE-*.txt), so the page needs no network.
const RED_HAT_MONO: &[u8] = include_bytes!("../../../viewer/fonts/red-hat-mono.woff2");
const HANKEN_GROTESK: &[u8] = include_bytes!("../../../viewer/fonts/hanken-grotesk.woff2");
// The mark a browser shows on the tab. The page under site/ serves its own
// copy, since it is published without this crate.
const ICON: &str = include_str!("../../../viewer/icon.svg");
const EXPLORER: &str = include_str!("../../../explorer/index.html");

/// Standard base64 with padding, for inlining a font as a data URL.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, byte)| n | (u32::from(*byte) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// The `@font-face` rules for the vendored typefaces, each inlined whole.
fn fonts_css() -> String {
    let face = |family: &str, bytes: &[u8], weights: &str| {
        format!(
            "@font-face {{ font-family:\"{family}\"; src:url(data:font/woff2;base64,{}) format(\"woff2\"); font-weight:{weights}; font-display:swap; }}",
            base64(bytes)
        )
    };
    format!(
        "{}\n    {}",
        face("Red Hat Mono", RED_HAT_MONO, "300 700"),
        face("Hanken Grotesk", HANKEN_GROTESK, "100 900")
    )
}

/// The mark as a data URL, so the tab has its icon with no file beside the page.
fn icon_url() -> String {
    format!("data:image/svg+xml;base64,{}", base64(ICON.as_bytes()))
}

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

/// A build as the page holds it: all of `design.json` but the text of the
/// KiCad boards it read, which only a build reads again. What the page
/// shows of a board is in `derived`.
fn page(built: &Built) -> Result<serde_json::Value, serde_json::Error> {
    let mut value = serde_json::to_value(built)?;
    if let Some(layouts) = value
        .get_mut("layouts")
        .and_then(serde_json::Value::as_object_mut)
    {
        layouts.remove("boards");
        if layouts.is_empty() {
            value.as_object_mut().map(|v| v.remove("layouts"));
        }
    }
    Ok(value)
}

pub fn render_html_against(
    design: &Built,
    previous: Option<&Built>,
) -> Result<String, serde_json::Error> {
    // Replace template tokens in a single pass: authored token-like text must
    // never be interpreted as a second template substitution.
    let json = inline_json(&page(design)?)?;
    let comparison = inline_json(&previous.map(page).transpose()?)?;
    // The sheets the design was written in, for the Source view.
    let sources = inline_json(&design.sources)?;
    // What the bench prints, and the commit for its title blocks.
    let bench =
        inline_json(&serde_json::json!({"commit": design.commit, "bench": crate::bench(design)}))?;
    let fonts = fonts_css();
    let icon = icon_url();
    let replacements = [
        ("__PF_DESIGN_JSON__", json.as_str()),
        ("__PF_PREVIOUS_JSON__", comparison.as_str()),
        ("__PF_SOURCES_JSON__", sources.as_str()),
        ("__PF_BENCH_JSON__", bench.as_str()),
        ("__PF_ELK_LICENSE__", ELK_LICENSE),
        ("__PF_ICON__", icon.as_str()),
        ("__PF_FONTS_CSS__", fonts.as_str()),
        ("__PF_VIEWER_CSS__", VIEWER_CSS),
        ("__PF_VIEWER_JS__", VIEWER_JS),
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

/// The library explorer's page: one library, read live from the files
/// `pf library serve` writes beside it (`library.json`, `sources.json`,
/// `library-status.json`). It carries no data of its own, so it is the same
/// page for every library.
pub fn render_explorer() -> String {
    let fonts = fonts_css();
    let icon = icon_url();
    let replacements = [
        ("__PF_ICON__", icon.as_str()),
        ("__PF_FONTS_CSS__", fonts.as_str()),
        ("__PF_VIEWER_CSS__", VIEWER_CSS),
        ("__PF_EXPLORER_JS__", EXPLORER_JS),
    ];
    EXPLORER
        .split_inclusive('\n')
        .map(|line| {
            for (token, value) in replacements {
                if line.contains(token) {
                    return line.replacen(token, value, 1);
                }
            }
            line.to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{base64, ICON};

    #[test]
    fn the_site_serves_the_same_mark_as_the_viewer() {
        assert_eq!(include_str!("../../../../site/icon.svg"), ICON);
    }

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }
}
