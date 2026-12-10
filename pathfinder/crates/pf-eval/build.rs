//! Embeds the standard library, every file under `std/`, in the crate, so a
//! `pf` binary carries the `@pf` it was built with and never reads the
//! checkout it came from. Writes `$OUT_DIR/std.rs`: each file by its path
//! inside `std/`, and a digest of them all that names the unpacked copy.
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let std_dir = Path::new(&manifest)
        .join("../../std")
        .canonicalize()
        .expect("the standard library is at std/ beside crates/");
    // A directory is scanned whole: a file added, changed or removed under
    // it runs this again.
    println!("cargo::rerun-if-changed={}", std_dir.display());
    let mut files = vec![];
    collect(&std_dir, &mut files);
    // By the name a load gives each, `/` between directories.
    let mut files: Vec<(String, PathBuf)> = files
        .into_iter()
        .map(|file| {
            let relative = file
                .strip_prefix(&std_dir)
                .unwrap()
                .to_str()
                .expect("std file names are UTF-8")
                .replace('\\', "/");
            (relative, file)
        })
        .collect();
    files.sort();
    // FNV-1a over each path and its bytes: stable across compilers, so the
    // same std unpacks to the same directory whoever built the binary.
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            digest ^= u64::from(*byte);
            digest = digest.wrapping_mul(0x0100_0000_01b3);
        }
    };
    let mut entries = String::new();
    for (relative, file) in &files {
        let bytes = std::fs::read(file).expect("std file is readable");
        feed(relative.as_bytes());
        feed(&[0]);
        feed(&(bytes.len() as u64).to_le_bytes());
        feed(&bytes);
        writeln!(
            entries,
            "    ({relative:?}, include_bytes!({:?})),",
            file.display().to_string()
        )
        .unwrap();
    }
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("std.rs");
    let code = format!(
        "/// Every file of the standard library, by its path inside `std/`.\n\
         pub(crate) const FILES: &[(&str, &[u8])] = &[\n{entries}];\n\
         /// A digest of [`FILES`], which names the directory they unpack to.\n\
         pub(crate) const DIGEST: &str = \"{digest:016x}\";\n"
    );
    std::fs::write(out, code).expect("OUT_DIR is writable");
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("std directory is readable") {
        let path = entry.expect("std entry is readable").path();
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}
