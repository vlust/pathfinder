//! The TypeScript types of the JSON the viewer and the library explorer
//! read, generated from the Rust types serde writes it with, so the two
//! sides of `design.json` cannot drift apart.
//!
//! One file, `viewer/src/design.gen.ts`, declares every type reachable from
//! what a page reads: the build (`design.json`), the sheets beside it
//! (`sources.json`), each aspect an instance or a type record states, the
//! catalogue of a library, and the comments, requests and sessions `pf
//! watch` and `pf library serve` keep. JSON a server builds by hand with
//! `json!` (`build-status.json`, the explorer's `library.json`) has no Rust
//! type and is not here.
use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use ts_rs::{TypeVisitor, TS};

use crate::{comments, requests, sessions};

const REGENERATE: &str =
    "PF_UPDATE_TYPES=1 cargo test --manifest-path pathfinder/Cargo.toml -p pf-cli --bin pf types";

/// Every declaration reachable from the types visited, by TypeScript name.
#[derive(Default)]
struct Declarations {
    seen: HashSet<TypeId>,
    by_name: BTreeMap<String, String>,
    clashes: BTreeSet<String>,
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // A primitive, a list or a map has no declaration of its own.
        if T::output_path().is_none() || !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        let declared = format!("{}export {}", T::docs().unwrap_or_default(), T::decl());
        // `serde_json::Value` stands in for ts-rs's own `JsonValue`: two
        // types with one declaration.
        let before = self.by_name.insert(T::ident(), declared.clone());
        if before.is_some_and(|before| before != declared) {
            self.clashes.insert(T::ident());
        }
        T::visit_dependencies(self);
    }
}

/// The file as the Rust types say it should be.
fn generated() -> String {
    let mut found = Declarations::default();
    // What the viewer reads: the build, the files beside it, and what its
    // JSON maps hold.
    pf_build::visit_types(&mut found);
    // What the library explorer reads.
    found.visit::<pf_eval::catalogue::Library>();
    // What the servers keep and take: comments, requests and sessions.
    found.visit::<comments::Comment>();
    found.visit::<comments::New>();
    found.visit::<comments::Change>();
    found.visit::<comments::Start>();
    found.visit::<requests::Request>();
    found.visit::<requests::New>();
    found.visit::<sessions::Session>();
    found.visit::<serde_json::Value>();
    assert!(
        found.clashes.is_empty(),
        "two Rust types are both called {:?} in TypeScript; give one a `#[ts(rename)]`",
        found.clashes
    );
    let undeclared: BTreeSet<String> = (found.by_name.values())
        .flat_map(|declared| referenced(declared))
        .filter(|name| !found.by_name.contains_key(name) && !BUILT_IN.contains(&name.as_str()))
        .collect();
    assert!(
        undeclared.is_empty(),
        "{undeclared:?} are referenced but not declared; visit them in `generated` or `pf_build::visit_types`"
    );
    let mut text = format!(
        "// Generated from the Rust types by pathfinder/crates/pf-cli/src/types.rs; do not edit.\n\
         // {REGENERATE} regenerates it.\n"
    );
    for declared in found.by_name.values() {
        text.push('\n');
        text.push_str(declared);
        text.push('\n');
    }
    text
}

/// What TypeScript declares itself that a hand-written shape uses.
const BUILT_IN: [&str; 2] = ["Array", "Omit"];

/// The type names a declaration uses: each capitalised word of its code,
/// outside its comments and its string literals.
fn referenced(declared: &str) -> Vec<String> {
    let mut code = String::new();
    let mut rest = declared;
    while let Some(at) = rest.find("/*") {
        code.push_str(&rest[..at]);
        rest = rest[at..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 2..]);
    }
    code.push_str(rest);
    let mut names = vec![];
    let mut quoted = false;
    let mut word = String::new();
    for c in code.chars().chain([' ']) {
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && (c.is_ascii_alphanumeric() || c == '_') {
            word.push(c);
            continue;
        }
        if word.starts_with(|c: char| c.is_ascii_uppercase()) {
            names.push(word.clone());
        }
        word.clear();
    }
    names
}

/// `viewer/src/design.gen.ts` is exactly what the Rust types serialize:
/// every field serde may leave out is optional, every rename and tag is
/// the one serde writes, and every type a declaration names is declared.
/// A change to a type that the file does not show fails here, naming the
/// command that writes the file again.
#[test]
fn the_viewer_types_are_the_rust_types() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../viewer/src/design.gen.ts");
    let expected = generated();
    if std::env::var_os("PF_UPDATE_TYPES").is_some() {
        std::fs::write(&path, &expected).unwrap();
        return;
    }
    let found = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        found == expected,
        "{} is not what the Rust types serialize; run `{REGENERATE}` from the repository root",
        path.display()
    );
}
