//! Bundles the viewer (`viewer/src/`) and the library explorer with
//! `viewer/build.mjs`, so the pages this crate writes carry the code as it
//! is now. Node and the viewer's packages are needed to build: `npm ci` in
//! `viewer/` installs them.
use std::path::Path;
use std::process::Command;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let viewer = Path::new(&manifest).join("../../viewer");
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("viewer");
    for input in [
        "src",
        "build.mjs",
        "package.json",
        "package-lock.json",
        "theme.css",
        "viewer.css",
        "elk.bundled.cjs",
        "../std/domains.json",
    ] {
        println!("cargo::rerun-if-changed={}", viewer.join(input).display());
    }
    if !viewer.join("node_modules").is_dir() {
        panic!(
            "the viewer's packages are missing: run `npm ci` in {} before building",
            viewer.display()
        );
    }
    let status = Command::new("node")
        .arg(viewer.join("build.mjs"))
        .arg(&out)
        .status()
        .unwrap_or_else(|error| panic!("could not run node to bundle the viewer: {error}"));
    if !status.success() {
        panic!("bundling the viewer failed ({status}); the errors are above");
    }
}
