//! The built file a person opens: one self-contained page, the viewer with
//! the build inlined, that needs no network and no file beside it.
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::Built;

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
// The viewer and the library explorer, each bundled into one script, and
// the look they share into one stylesheet, by `viewer/build.mjs`, which this
// crate's build script runs.
const VIEWER_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/viewer.css"));
const VIEWER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/viewer.js"));
const MANUFACTURING: &str = include_str!("../../../viewer/manufacturing.html");
const MANUFACTURING_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/manufacturing.css"));
const MANUFACTURING_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/manufacturing.js"));
const EXPLORER_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/explorer.js"));
const WORKSPACE_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/workspace.js"));
const WORKSPACE_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer/workspace.css"));
// The viewer's two typefaces, vendored beside it under the SIL Open Font
// License 1.1 (viewer/fonts/LICENSE-*.txt), so the page needs no network.
const RED_HAT_MONO: &[u8] = include_bytes!("../../../viewer/fonts/red-hat-mono.woff2");
const HANKEN_GROTESK: &[u8] = include_bytes!("../../../viewer/fonts/hanken-grotesk.woff2");
// The mark a browser shows on the tab. The page under site/ serves its own
// copy, since it is published without this crate.
const ICON: &str = include_str!("../../../viewer/icon.svg");
const EXPLORER: &str = include_str!("../../../explorer/index.html");
const WORKSPACE: &str = include_str!("../../../workspace/index.html");

/// The variable that names a viewer directory (`pathfinder/viewer`) to
/// assemble pages from instead of the viewer this binary was built with.
pub const VIEWER_DIR: &str = "PF_VIEWER";

/// The files a page is assembled from. A `pf` binary carries the viewer it
/// was built with; with [`VIEWER_DIR`] set they are read from that directory
/// on every build, its page templates as they are and its scripts from
/// `dist/`, where `npm run dev` rebundles them on every save. A change to the
/// viewer then needs no rebuilt `pf`, and `pf watch` reloads the page on it.
struct Viewer {
    template: Cow<'static, str>,
    explorer: Cow<'static, str>,
    css: Cow<'static, str>,
    js: Cow<'static, str>,
    work: Cow<'static, str>,
    work_js: Cow<'static, str>,
    work_css: Cow<'static, str>,
    explorer_js: Cow<'static, str>,
}

impl Viewer {
    fn bundled() -> Viewer {
        Viewer {
            template: TEMPLATE.into(),
            explorer: EXPLORER.into(),
            css: VIEWER_CSS.into(),
            js: VIEWER_JS.into(),
            explorer_js: EXPLORER_JS.into(),
            work: MANUFACTURING.into(),
            work_js: MANUFACTURING_JS.into(),
            work_css: MANUFACTURING_CSS.into(),
        }
    }

    fn current() -> Viewer {
        let Some(dir) = viewer_dir() else {
            return Viewer::bundled();
        };
        let [template, explorer, css, js, explorer_js, work, work_js, work_css] =
            viewer_paths(&dir);
        let read = |path: &PathBuf| {
            std::fs::read_to_string(path)
                .map(Cow::Owned)
                .map_err(|error| format!("{}: {error}", path.display()))
        };
        let read = || -> Result<Viewer, String> {
            Ok(Viewer {
                template: read(&template)?,
                explorer: read(&explorer)?,
                css: read(&css)?,
                js: read(&js)?,
                explorer_js: read(&explorer_js)?,
                work: read(&work)?,
                work_js: read(&work_js)?,
                work_css: read(&work_css)?,
            })
        };
        read().unwrap_or_else(|error| {
            eprintln!(
                "warning: {VIEWER_DIR} names a viewer that cannot be read ({error}); \
                 run `npm run dev` there. The viewer built into pf is used."
            );
            Viewer::bundled()
        })
    }
}

fn viewer_dir() -> Option<PathBuf> {
    std::env::var_os(VIEWER_DIR)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

fn viewer_paths(dir: &Path) -> [PathBuf; 8] {
    [
        dir.join("index.html"),
        dir.join("../explorer/index.html"),
        dir.join("dist/viewer.css"),
        dir.join("dist/viewer.js"),
        dir.join("dist/explorer.js"),
        dir.join("manufacturing.html"),
        dir.join("dist/manufacturing.js"),
        dir.join("dist/manufacturing.css"),
    ]
}

/// The files of the viewer [`VIEWER_DIR`] names, for `pf watch` to rebuild
/// the page when one changes; none when pages use the built-in viewer.
pub fn viewer_files() -> Vec<PathBuf> {
    viewer_dir().map_or_else(Vec::new, |dir| viewer_paths(&dir).into())
}

/// What tells one viewer from another, so a page served live can tell that
/// the page it was loaded from has a new viewer and reload.
pub fn viewer_revision() -> String {
    Viewer::current().revision()
}

impl Viewer {
    /// A page carries its viewer's revision (`<meta name="pf-viewer">`), and
    /// the build status names the current one: they differ when the page
    /// was assembled with a viewer that has since changed.
    fn revision(&self) -> String {
        let viewer = self;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for file in [
            &viewer.template,
            &viewer.explorer,
            &viewer.css,
            &viewer.js,
            &viewer.explorer_js,
            &viewer.work,
            &viewer.work_js,
            &viewer.work_css,
        ] {
            file.hash(&mut hash);
        }
        format!("{:016x}", hash.finish())
    }
}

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

/// Escape HTML delimiters as JSON strings are serialized. Large strings
/// (usually base64 meshes) can be copied straight to the output buffer.
struct InScript;
impl serde_json::ser::Formatter for InScript {
    fn write_string_fragment<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> std::io::Result<()> {
        let bytes = fragment.as_bytes();
        if bytes.len() > 256 && ![b'&', b'<', b'>', 0xe2].iter().any(|b| bytes.contains(b)) {
            return writer.write_all(bytes);
        }
        let mut from = 0;
        for (at, ch) in fragment.char_indices() {
            let escape = match ch {
                '&' => b"\\u0026",
                '<' => b"\\u003c",
                '>' => b"\\u003e",
                '\u{2028}' => b"\\u2028",
                '\u{2029}' => b"\\u2029",
                _ => continue,
            };
            writer.write_all(&bytes[from..at])?;
            writer.write_all(escape)?;
            from = at + ch.len_utf8();
        }
        writer.write_all(&bytes[from..])
    }
}

fn inline_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    let mut buffer = Vec::new();
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut buffer,
        InScript,
    ))?;
    Ok(String::from_utf8(buffer).expect("JSON is UTF-8"))
}

fn inline_build(design: &Built) -> Result<String, serde_json::Error> {
    if design.layouts.boards.is_empty() {
        inline_json(design)
    } else {
        inline_json(&page(design)?)
    }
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
    Ok(render_live_html(design, previous)?.html)
}

/// A page and the revisions already in it. A live viewer can check the small
/// build status without downloading and comparing the graph it opened with.
pub struct LivePage {
    pub html: String,
    pub manufacturing: String,
    pub bench: String,
    pub graph: String,
    pub viewer: String,
}

pub fn render_live_html(
    design: &Built,
    previous: Option<&Built>,
) -> Result<LivePage, serde_json::Error> {
    viewer_html(design, previous, inline_build(design)?)
}

/// A snapshot carries the triangles of solids that only the original
/// project could read. Use them for pictures, never as engineering inputs.
pub fn render_snapshot(
    design: &Built,
    saved: &serde_json::Value,
) -> Result<String, serde_json::Error> {
    let mut value = page(design)?;
    if let Some(scenes) = saved["derived"]["scenes"]
        .as_array()
        .filter(|v| !v.is_empty())
    {
        value["derived"]["scenes"] = serde_json::Value::Array(scenes.clone());
    }
    Ok(viewer_html(design, None, inline_json(&value)?)?.html)
}

fn viewer_html(
    design: &Built,
    previous: Option<&Built>,
    json: String,
) -> Result<LivePage, serde_json::Error> {
    // Replace template tokens in a single pass: authored token-like text must
    // never be interpreted as a second template substitution.
    let comparison = match previous {
        Some(old) => inline_build(old)?,
        None => "null".to_owned(),
    };
    // The sheets the design was written in, for the Source view.
    let sources = inline_json(&design.sources)?;
    // What the bench prints, and the commit for its title blocks.
    let mut entries = crate::reports::bench_entries(design);
    for one in &mut entries {
        // A changed sheet can keep the same assembly name and Git commit.
        // Never apply checkmarks to a different set of instructions.
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_vec(&(&design.commit, &one))?.hash(&mut hash);
        one["revision"] = format!("{:016x}", hash.finish()).into();
    }
    let bench = inline_json(&serde_json::json!({"commit": design.commit, "bench": entries}))?;
    entries.retain(|one| one["kind"] != "rack");
    for one in &mut entries {
        if let Some(record) = one.as_object_mut() {
            record.remove("bill");
        }
    }
    let instructions =
        inline_json(&serde_json::json!({"commit": design.commit, "bench": entries}))?;
    let fonts = fonts_css();
    let icon = icon_url();
    let viewer = Viewer::current();
    let revision = viewer.revision();
    // The viewer carries the empty template to export just the selected
    // assembly. The build directory also gets the complete set of jobs.
    let shell = substitute(
        &viewer.work,
        &[
            ("__PF_ICON__", &icon),
            ("__PF_FONTS_CSS__", &fonts),
            ("__PF_MANUFACTURING_CSS__", &viewer.work_css),
            ("__PF_MANUFACTURING_JS__", &viewer.work_js),
        ],
    );
    let (head, tail) = shell
        .split_once("__PF_WORK_JSON__")
        .expect("work template has data slot");
    let manufacturing = format!("{head}{instructions}{tail}");
    let template = inline_json(&(head, tail))?;
    // Include source-only edits. Changing the comparison alone must not
    // invalidate the current drawing.
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut hash);
    sources.hash(&mut hash);
    let graph = format!("{:016x}", hash.finish());
    let replacements = [
        ("__PF_GRAPH_REVISION__", graph.as_str()),
        ("__PF_DESIGN_JSON__", json.as_str()),
        ("__PF_VIEWER_REVISION__", revision.as_str()),
        ("__PF_PREVIOUS_JSON__", comparison.as_str()),
        ("__PF_SOURCES_JSON__", sources.as_str()),
        ("__PF_BENCH_JSON__", bench.as_str()),
        ("__PF_MANUFACTURING_JSON__", template.as_str()),
        ("__PF_ICON__", icon.as_str()),
        ("__PF_FONTS_CSS__", fonts.as_str()),
        ("__PF_VIEWER_CSS__", &*viewer.css),
        ("__PF_VIEWER_JS__", &*viewer.js),
    ];
    let html = substitute(&viewer.template, &replacements);
    Ok(LivePage {
        html,
        manufacturing,
        bench,
        graph,
        viewer: revision,
    })
}

/// The library explorer's page: one library, read live from the files
/// `pf library serve` writes beside it (`library.json`, `sources.json`,
/// `library-status.json`). It carries no data of its own, so it is the same
/// page for every library.
pub fn render_explorer() -> String {
    let fonts = fonts_css();
    let icon = icon_url();
    let viewer = Viewer::current();
    let replacements = [
        ("__PF_ICON__", icon.as_str()),
        ("__PF_FONTS_CSS__", fonts.as_str()),
        ("__PF_VIEWER_CSS__", &*viewer.css),
        ("__PF_EXPLORER_JS__", &*viewer.explorer_js),
    ];
    substitute(&viewer.explorer, &replacements)
}

fn substitute(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut html = String::with_capacity(
        template.len() + replacements.iter().map(|(_, v)| v.len()).sum::<usize>(),
    );
    for line in template.split_inclusive('\n') {
        if let Some((before, value, after)) = replacements.iter().find_map(|(token, value)| {
            line.split_once(token)
                .map(|(before, after)| (before, *value, after))
        }) {
            html.push_str(before);
            html.push_str(value);
            html.push_str(after);
        } else {
            html.push_str(line);
        }
    }
    html
}

/// The workspace's page: the rail of environments and the frames each
/// design's viewer and each library's explorer are shown in, read live
/// from what `pf develop` serves beside it. Like the explorer's, it carries no
/// data of its own.
pub fn render_workspace() -> String {
    let fonts = fonts_css();
    let icon = icon_url();
    let replacements = [
        ("__PF_ICON__", icon.as_str()),
        ("__PF_FONTS_CSS__", fonts.as_str()),
        ("__PF_WORKSPACE_CSS__", WORKSPACE_CSS),
        ("__PF_WORKSPACE_JS__", WORKSPACE_JS),
    ];
    substitute(WORKSPACE, &replacements)
}

#[cfg(test)]
mod tests {
    use super::{base64, inline_json, ICON};

    #[test]
    fn json_in_a_script_cannot_close_it_or_end_a_line() {
        let text = "</script>&<b>\u{2028}\u{2029}–—\u{2027}ok";
        // Each written as JSON writes it, escaped: the same text read back.
        let inlined = inline_json(&text).unwrap();
        assert_eq!(
            inlined,
            // U+2027 and the dashes share the first byte of U+2028 and
            // stay as they are.
            "\"\\u003c/script\\u003e\\u0026\\u003cb\\u003e\\u2028\\u2029–—\u{2027}ok\""
        );
        assert_eq!(serde_json::from_str::<String>(&inlined).unwrap(), text);
    }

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
