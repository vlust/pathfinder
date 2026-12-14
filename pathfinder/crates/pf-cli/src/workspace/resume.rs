//! A workspace already has the published pages. Keep the small amount of
//! state needed to reopen them, with the reads that produced them. Check the
//! files the browser will read too: a stopped or failed build may have
//! replaced only some of them. A comparison can expire independently.
use pf_eval::cache::{self, Key, Reads};
use serde::{de::DeserializeOwned, Serialize};

use super::{Design, DesignState};

const PAGES: &[&str] = &[
    "index.html",
    "manufacturing.html",
    "bench.json",
    "design.json",
    "sources.json",
];
const COMPARISON: &[&str] = &["baseline.json", "baseline-sources.json", "changes.json"];

fn key(design: &Design, kind: &str) -> Option<Key> {
    Some(Key::new(&[
        kind.as_bytes(),
        design.root.as_os_str().as_encoded_bytes(),
        design.output.as_os_str().as_encoded_bytes(),
        pf_eval::standard_root()
            .ok()?
            .as_os_str()
            .as_encoded_bytes(),
    ]))
}

fn save(design: &Design, kind: &str, files: &[&str], reads: Reads, data: impl Serialize) {
    let Some(key) = key(design, kind) else { return };
    let (complete, outputs) = cache::recording(|| {
        files
            .iter()
            .all(|file| cache::read(design.output.join(file)).is_ok())
    });
    if complete {
        if let Ok(bytes) = serde_json::to_vec(&(reads, outputs, data)) {
            cache::put("workspace", &key, &bytes);
        }
    }
}

fn load<T: DeserializeOwned>(design: &Design, kind: &str) -> Option<T> {
    let bytes = cache::get("workspace", &key(design, kind)?)?;
    let (reads, outputs, data): (Reads, Reads, T) = serde_json::from_slice(&bytes).ok()?;
    (reads.hold() && outputs.hold()).then_some(data)
}

pub(super) fn save_page(
    design: &Design,
    reads: Reads,
    state: &DesignState,
    commit: Option<pf_build::Commit>,
) {
    save(design, "page", PAGES, reads, (state, commit));
}

pub(super) fn page(design: &Design, viewer: &str) -> Option<DesignState> {
    let (mut state, commit): (DesignState, Option<pf_build::Commit>) = load(design, "page")?;
    if state.viewer.as_deref() != Some(viewer)
        || (design.root.extension().is_some_and(|ext| ext == "star")
            && commit != pf_build::commit(design.root.parent()?))
    {
        return None;
    }
    state.state = "ready";
    state.built = true;
    Some(state)
}

pub(super) fn save_comparison(design: &Design, reads: Reads, state: &DesignState) {
    if let (Some(graph), Some(base), Some(changes)) = (&state.graph, &state.base, &state.changes) {
        save(
            design,
            "comparison",
            COMPARISON,
            reads,
            (graph, base, changes),
        );
    }
}

pub(super) fn comparison(design: &Design, graph: &str, base: &str) -> Option<serde_json::Value> {
    let (previous, commit, changes): (String, String, _) = load(design, "comparison")?;
    (previous == graph && commit == base).then_some(changes)
}
