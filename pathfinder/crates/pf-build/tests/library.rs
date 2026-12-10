//! A library checked whole: its files read, and the sheets in its `tests/`
//! build and pass their checks.
use std::fs;
use std::path::PathBuf;

struct Library(PathBuf);
impl Library {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("pf-library-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, source) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        Self(root)
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_librarys_test_sheets_are_built_and_a_broken_one_fails_its_check() {
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries": {"lib": "."}}"#),
        (
            "parts.star",
            "load('@pf/components.star', 'ComponentType')\n\
             BLOCK = ComponentType('lib.BLOCK', pins = {'p1': '1', 'p2': '2'}, doc = 'A block.')\n",
        ),
        (
            "tests/block.star",
            "\"\"\"One block.\"\"\"\nload('@lib/parts.star', 'BLOCK')\nx1 = BLOCK('X1', p1 = Net('A'), p2 = Net('B'))\n",
        ),
    ]);
    let root = library.0.to_string_lossy().into_owned();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(passed, "{report}");
    assert!(report.contains("@lib/tests/block.star: "), "{report}");
    assert!(report.contains("1 files, 1 types"), "{report}");
    assert!(report.contains(", 1 test sheets pass"), "{report}");
    fs::write(
        library.0.join("tests/broken.star"),
        "\"\"\"Broken.\"\"\"\nload('@lib/parts.star', 'BLOCK')\nBLOCK('X1', p3 = Net('A'))\n",
    )
    .unwrap();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(!passed, "{report}");
    assert!(
        report.contains("@lib/tests/broken.star: does not build: "),
        "{report}"
    );
    assert!(report.contains("broken.star:3"), "{report}");
    assert!(report.contains(", 1 of 2 test sheets fail"), "{report}");
}
