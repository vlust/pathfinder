//! The language server resolves module paths the way a build does, against the
//! real showcase design, so the editor and the evaluator never disagree.

use pf_cli::lsp::Context;
use starlark_lsp::server::{LspContext, LspUri};
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn file(relative: &str) -> LspUri {
    LspUri::File(repo().join(relative))
}

fn resolved(context: &Context, path: &str, from: &str) -> PathBuf {
    match context.resolve_load(path, &file(from), None).unwrap() {
        LspUri::File(path) => path.strip_prefix(repo()).unwrap().to_owned(),
        other => panic!("{path} resolved to {other}"),
    }
}

#[test]
fn every_path_form_names_the_file_a_build_loads() {
    let context = Context::new();
    let junction = "examples/stand-showcase/junction.star";
    // A shared library, by the name pathfinder.json gives it.
    assert_eq!(
        resolved(&context, "@hardware/wago.star", junction),
        Path::new("libraries/hardware/wago.star")
    );
    // The bundled standard library.
    assert_eq!(
        resolved(&context, "@pf/drawing.star", junction),
        Path::new("pathfinder/std/drawing.star")
    );
    // A project path, without knowing which entry file the build starts from.
    assert_eq!(
        resolved(&context, "//lib/interfaces.star", junction),
        Path::new("examples/stand-showcase/lib/interfaces.star")
    );
    // A path relative to the current file.
    assert_eq!(
        resolved(
            &context,
            "cabinet.star",
            "examples/stand-showcase/plant.star"
        ),
        Path::new("examples/stand-showcase/cabinet.star")
    );
    // A project path from a nested file still finds the design's own lib.
    assert_eq!(
        resolved(
            &context,
            "//lib/interfaces.star",
            "examples/stand-showcase/lib/interfaces.star"
        ),
        Path::new("examples/stand-showcase/lib/interfaces.star")
    );
    assert!(context
        .resolve_load("@nowhere/x.star", &file(junction), None)
        .unwrap_err()
        .contains("pathfinder.json"));
}

#[test]
fn a_module_path_in_a_string_is_a_link_and_other_strings_are_not() {
    let context = Context::new();
    let plant = file("examples/stand-showcase/plant.star");
    let target = context
        .resolve_string_literal("cabinet.star", &plant, None)
        .unwrap()
        .expect("Module(\"cabinet.star\") opens the module");
    assert_eq!(target.uri, file("examples/stand-showcase/cabinet.star"));
    assert!(context
        .resolve_string_literal("X2.1", &plant, None)
        .unwrap()
        .is_none());
}

#[test]
fn designs_report_no_pathfinder_names_as_undefined() {
    let context = Context::new();
    for design in [
        "examples/stand-showcase/plant.star",
        "examples/stand-showcase/junction.star",
        "examples/stand-showcase/cabinet.star",
        "examples/stand-showcase/harness.star",
        "examples/stand-showcase/lib/interfaces.star",
        "examples/stand-showcase/lib/policies.star",
        "libraries/hardware/wago.star",
    ] {
        let uri = file(design);
        let source = context.get_load_contents(&uri).unwrap().unwrap();
        let result = context.parse_file_with_contents(&uri, source);
        assert!(result.ast.is_some(), "{design} parses");
        let messages: Vec<_> = result.diagnostics.iter().map(|d| &d.message).collect();
        assert!(messages.is_empty(), "{design}: {messages:?}");
    }
}

#[test]
fn loads_are_rendered_by_library_name_or_relative_to_the_file() {
    let context = Context::new();
    let junction = file("examples/stand-showcase/junction.star");
    assert_eq!(
        context
            .render_as_load(&file("libraries/hardware/wago.star"), &junction, None)
            .unwrap(),
        "@hardware/wago.star"
    );
    assert_eq!(
        context
            .render_as_load(
                &file("examples/stand-showcase/lib/interfaces.star"),
                &junction,
                None
            )
            .unwrap(),
        "lib/interfaces.star"
    );
}

#[test]
fn hover_shows_what_a_builtin_and_a_prelude_name_say_about_themselves() {
    let context = Context::new();
    let environment = context.get_environment(&file("examples/relay-cabinet/plant.star"));
    let summary = |name: &str| {
        environment
            .members
            .get(name)
            .and_then(|item| item.get_doc_summary())
            .unwrap_or_default()
            .to_owned()
    };
    // A builtin, a std function every sheet has, and a std value.
    assert!(summary("Component").starts_with("One component"));
    assert!(summary("Cabinet").starts_with("This module is built as one cabinet"));
    assert!(summary("System").starts_with("This module is the top level"));
    assert!(summary("Net").starts_with("The electrical net type"));
}

#[test]
fn the_standard_library_takes_no_argument_it_does_not_use() {
    let context = Context::new();
    for entry in std::fs::read_dir(repo().join("pathfinder/std")).unwrap() {
        let path = entry.unwrap().path();
        let uri = LspUri::File(path.clone());
        let source = context.get_load_contents(&uri).unwrap().unwrap();
        let result = context.parse_file_with_contents(&uri, source);
        let unused: Vec<_> = (result.diagnostics.iter())
            .map(|d| &d.message)
            .filter(|m| m.starts_with("Unused argument"))
            .collect();
        assert!(unused.is_empty(), "{}: {unused:?}", path.display());
    }
}
