//! What a project is: the designs it builds, and where each named library
//! comes from, a directory or a commit of a git repository that `pf` checks
//! out once and keeps.
//!
//! `pathfinder.json` names each design by the root sheet it is built from,
//! and each library a project loads as `@name/...`:
//!
//! ```json
//! {"designs": {"stand": "stand/plant.star", "bench": "bench/plant.star"},
//!  "libraries": {
//!   "hardware": "libraries/hardware",
//!   "pf-library": {"git": "git@github.com:vlust/pf-library.git", "rev": "3f2a…"}
//! }}
//! ```
//!
//! A design's root sheet is relative to the manifest; [`designs`] reads
//! them, and `pf develop` builds every one into one workspace.
//!
//! A directory is relative to the manifest. A git library is pinned to one
//! commit, by its full id, so a project builds the same on every machine
//! that can read it; `path` names a subdirectory when the library is not the
//! whole repository. [`update`] moves the pin, and `pf library update` calls
//! it.
//!
//! The repository is fetched with the system `git`, so a private one is read
//! with the reader's own SSH key or credential helper and `pf` holds no
//! token. It is cloned once into the cache, `$PF_CACHE` or
//! `~/.cache/pathfinder`, keyed by URL and commit, and never changed there
//! after. Git LFS objects are not fetched: a build reads the sheets, never
//! the datasheets kept beside them.
//!
//! `pathfinder.local.json` beside the manifest is the reader's own and is
//! never committed. It has the same form and wins by name, so a library can
//! be changed in a working copy together with a design that uses it, and
//! everything that reads the manifest, `watch`, the language server and the
//! editor, reads it too.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

/// The file beside `pathfinder.json` that names a reader's working copies.
pub const LOCAL_MANIFEST: &str = "pathfinder.local.json";

/// Where one library named in a manifest comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A directory, already resolved against the manifest.
    Directory(PathBuf),
    /// A commit of a git repository, and the subdirectory that is the
    /// library, if it is not the whole repository.
    Git {
        url: String,
        rev: String,
        path: Option<String>,
    },
}

/// A manifest entry that cannot be used, and the place that says so:
/// `file:line:column`, as an evaluation error names a sheet line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub at: String,
    pub message: String,
}

/// What a manifest may name.
const MANIFEST_FIELDS: [&str; 2] = ["designs", "libraries"];

/// The text and the object of a manifest, or where it cannot be read.
fn object(
    manifest: &Path,
) -> Result<(String, String, serde_json::Map<String, serde_json::Value>), Refused> {
    let file = manifest.display().to_string();
    let text = crate::cache::read_to_string(manifest).map_err(|error| Refused {
        at: file.clone(),
        message: error.to_string(),
    })?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|error| Refused {
        at: format!("{file}:{}:{}", error.line(), error.column()),
        message: error.to_string(),
    })?;
    let serde_json::Value::Object(object) = value else {
        return Err(Refused {
            at: format!("{file}:1:1"),
            message: "a manifest is an object".into(),
        });
    };
    Ok((file, text, object))
}

/// A design name is also a single path segment in a workspace URL.
pub fn design_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// The designs a project's manifest names, by name: each
/// by its name and its root sheet, resolved against the manifest. A name is
/// what the workspace shows and addresses it by, so it is a word: letters,
/// digits, `-` and `_`. A root is a `.star` sheet inside the project.
pub fn designs(manifest: &Path) -> Result<Vec<(String, PathBuf)>, Refused> {
    let (file, text, object) = object(manifest)?;
    let Some(entries) = object.get("designs") else {
        return Ok(Vec::new());
    };
    let entries = entries.as_object().ok_or_else(|| Refused {
        at: place(&file, &text, "designs", None),
        message: "\"designs\" is an object from each name to its root sheet".into(),
    })?;
    let directory = manifest.parent().unwrap_or(Path::new("."));
    entries
        .iter()
        .map(|(name, entry)| {
            let refuse = |message: String| Refused {
                at: place(&file, &text, name, None),
                message: format!("design {name:?}: {message}"),
            };
            if !design_name(name) {
                return Err(refuse(
                    "a design's name is letters, digits, '-' and '_'".into(),
                ));
            }
            let serde_json::Value::String(root) = entry else {
                return Err(refuse(
                    "a design is the path of its root sheet, a string".into(),
                ));
            };
            let path = Path::new(root);
            if path.is_absolute()
                || path
                    .components()
                    .any(|c| c == std::path::Component::ParentDir)
            {
                return Err(refuse(format!("{root:?} is not inside the project")));
            }
            if path.extension().is_none_or(|ext| ext != "star") {
                return Err(refuse(format!("{root:?} is not a .star sheet")));
            }
            Ok((name.clone(), directory.join(path)))
        })
        .collect()
}

/// The libraries one manifest file names, by name.
pub fn read(manifest: &Path) -> Result<Vec<(String, Source)>, Refused> {
    let (file, text, object) = object(manifest)?;
    if let Some(key) = object
        .keys()
        .find(|key| !MANIFEST_FIELDS.contains(&key.as_str()))
    {
        return Err(Refused {
            at: place(&file, &text, key, None),
            message: format!(
                "unknown manifest field {key:?}; a manifest names \"designs\" and \"libraries\""
            ),
        });
    }
    let Some(entries) = object.get("libraries") else {
        return Ok(Vec::new());
    };
    let entries = entries.as_object().ok_or_else(|| Refused {
        at: place(&file, &text, "libraries", None),
        message: "\"libraries\" is an object from each name to where it comes from".into(),
    })?;
    let directory = manifest.parent().unwrap_or(Path::new("."));
    entries
        .iter()
        .map(|(name, entry)| {
            let refuse = |field: Option<&str>, message: String| Refused {
                at: place(&file, &text, name, field),
                message: format!("library {name:?}: {message}"),
            };
            let source = match entry {
                serde_json::Value::String(path) => Source::Directory(directory.join(path)),
                serde_json::Value::Object(fields) => {
                    if let Some(key) = fields.keys().find(|k| !["git", "rev", "path"].contains(&k.as_str())) {
                        return Err(refuse(
                            Some(key),
                            format!("unknown field {key:?}; a git library is {{\"git\", \"rev\", \"path\"}}"),
                        ));
                    }
                    let text_of = |key: &str| match fields.get(key) {
                        None => Ok(None),
                        Some(serde_json::Value::String(text)) => Ok(Some(text.clone())),
                        Some(_) => Err(refuse(Some(key), format!("{key:?} is a string"))),
                    };
                    let url = text_of("git")?
                        .ok_or_else(|| refuse(None, "a library is a directory or {\"git\": url, \"rev\": commit}".into()))?;
                    let rev = text_of("rev")?.ok_or_else(|| {
                        refuse(Some("git"), "a git library is pinned: give \"rev\", the full id of a commit; `pf library update` writes it".into())
                    })?;
                    if !is_commit(&rev) {
                        return Err(refuse(
                            Some("rev"),
                            format!("\"rev\" is the full id of a commit, 40 hexadecimal digits, not {rev:?}; `pf library update {name} --rev {rev}` pins what it names"),
                        ));
                    }
                    let path = text_of("path")?;
                    if path.as_deref().is_some_and(|path| {
                        Path::new(path).is_absolute()
                            || Path::new(path).components().any(|c| c == std::path::Component::ParentDir)
                    }) {
                        return Err(refuse(Some("path"), "\"path\" is a subdirectory of the repository".into()));
                    }
                    Source::Git { url, rev, path }
                }
                _ => return Err(refuse(None, "a library is a directory or {\"git\": url, \"rev\": commit}".into())),
            };
            Ok((name.clone(), source))
        })
        .collect()
}

/// The libraries a manifest names, with the reader's working copies from
/// `pathfinder.local.json` beside it in place of the ones they name.
pub fn named(manifest: &Path) -> Result<Vec<(String, Source)>, Refused> {
    let mut libraries = read(manifest)?;
    let local = manifest.with_file_name(LOCAL_MANIFEST);
    if crate::cache::is_file(&local) {
        for (name, source) in read(&local)? {
            match libraries.iter_mut().find(|(known, _)| *known == name) {
                Some(entry) => entry.1 = source,
                None => libraries.push((name, source)),
            }
        }
    }
    Ok(libraries)
}

/// The directory a library is read from: a directory as named, a git
/// library checked out into the cache first if it is not there yet.
pub fn root(name: &str, source: &Source, manifest: &Path) -> Result<PathBuf, Refused> {
    match source {
        Source::Directory(path) => Ok(path.clone()),
        Source::Git { url, rev, path } => {
            let place = || {
                let file = manifest.display().to_string();
                let text = crate::cache::read_to_string(manifest).unwrap_or_default();
                place(&file, &text, name, Some("rev"))
            };
            let checkout = checkout(url, rev).map_err(|message| Refused {
                at: place(),
                message: format!("@{name}: {message}"),
            })?;
            let root = match path {
                Some(path) => checkout.join(path),
                None => checkout,
            };
            if !crate::cache::is_dir(&root) {
                return Err(Refused {
                    at: place(),
                    message: format!(
                        "@{name}: {url} has no directory {:?} at {rev}",
                        path.as_deref().unwrap_or("")
                    ),
                });
            }
            Ok(root)
        }
    }
}

/// Where fetched libraries are kept: `$PF_CACHE`, else
/// `$XDG_CACHE_HOME/pathfinder`, else `~/.cache/pathfinder`.
pub fn cache_root() -> PathBuf {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    var("PF_CACHE")
        .or_else(|| var("XDG_CACHE_HOME").map(|cache| cache.join("pathfinder")))
        .or_else(|| var("HOME").map(|home| home.join(".cache/pathfinder")))
        .unwrap_or_else(|| std::env::temp_dir().join("pathfinder-cache"))
}

/// What fetching a commit already failed with in this process: a watcher
/// asks for its libraries on every scan, and must not run `git` each time
/// for a repository it cannot read. A changed `rev` is a new key.
static FAILED: Mutex<BTreeMap<(String, String), String>> = Mutex::new(BTreeMap::new());

/// The checkout of `rev` of `url` in the cache, made now if it is not there.
fn checkout(url: &str, rev: &str) -> Result<PathBuf, String> {
    let target = cache_root().join("git").join(key(url)).join(rev);
    if target.is_dir() {
        return Ok(target);
    }
    let failed = (url.to_owned(), rev.to_owned());
    if let Some(message) = FAILED.lock().unwrap().get(&failed) {
        return Err(message.clone());
    }
    let result = fetch(url, rev, &target);
    if let Err(message) = &result {
        FAILED.lock().unwrap().insert(failed, message.clone());
    }
    result.map(|()| target)
}

fn fetch(url: &str, rev: &str, target: &Path) -> Result<(), String> {
    let parent = target.parent().unwrap();
    fs::create_dir_all(parent)
        .map_err(|error| format!("cannot write the cache {}: {error}", parent.display()))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temporary = parent.join(format!(".{rev}.{}.{stamp}", std::process::id()));
    let result = (|| {
        git(
            None,
            &[
                "clone",
                "--quiet",
                "--no-checkout",
                url,
                &temporary.to_string_lossy(),
            ],
        )
        .map_err(|error| reading(url, &error))?;
        git(
            Some(&temporary),
            &[
                "-c",
                "advice.detachedHead=false",
                "checkout",
                "--quiet",
                "--detach",
                rev,
            ],
        )
        .map_err(|_| format!("{url} has no commit {rev}"))?;
        fs::rename(&temporary, target).or_else(|error| {
            // Another process may have made the same checkout meanwhile.
            if target.is_dir() {
                Ok(())
            } else {
                Err(format!(
                    "cannot keep the checkout in {}: {error}",
                    target.display()
                ))
            }
        })
    })();
    if temporary.exists() {
        let _ = fs::remove_dir_all(&temporary);
    }
    result
}

/// Never ask on a terminal nobody may be reading, and never fetch large
/// files a build does not read.
const QUIET: [(&str, &str); 3] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_LFS_SKIP_SMUDGE", "1"),
    ("GIT_SSH_COMMAND", "ssh -o BatchMode=yes"),
];

/// Run `git` with `args`, in `dir` when given; its standard output, or the
/// last thing it said on failure.
fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    command.args(args).envs(QUIET);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        let lines: Vec<&str> = said
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        // git says what went wrong first, on its `fatal:` line, and then
        // what it guesses about it.
        let fatal = lines.iter().find_map(|line| line.strip_prefix("fatal: "));
        Err(fatal
            .or(lines.last().copied())
            .unwrap_or("git failed")
            .to_owned())
    }
}

/// What a failed read of `url` means for the reader: most often, that the
/// repository is private and this machine has no access to it.
fn reading(url: &str, said: &str) -> String {
    format!(
        "cannot read {url} ({said}); if it is private, this machine needs read access to it through git, or a working copy named in {LOCAL_MANIFEST}"
    )
}

/// A full commit id.
pub fn is_commit(rev: &str) -> bool {
    rev.len() == 40
        && rev
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// A URL as one directory name.
fn key(url: &str) -> String {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    let bare = bare.strip_suffix(".git").unwrap_or(bare);
    bare.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_owned()
}

/// Where in a manifest's text `name`, or its `field`, is written, as
/// `file:line:column`; the file's first line when it cannot be found.
fn place(file: &str, text: &str, name: &str, field: Option<&str>) -> String {
    let quoted = |word: &str| format!("\"{word}\"");
    let start = text
        .find(&format!("{}:", quoted(name)))
        .or_else(|| text.find(&quoted(name)));
    let found = start.map(|start| {
        field
            .and_then(|field| text[start..].find(&quoted(field)).map(|at| start + at))
            .unwrap_or(start)
    });
    let Some(offset) = found else {
        return format!("{file}:1:1");
    };
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = offset - before.rfind('\n').map_or(0, |n| n + 1) + 1;
    format!("{file}:{line}:{column}")
}

/// Pin the git library `name` of `manifest` to the commit `reference` names
/// in its repository, its remote HEAD when none is given, and check that
/// commit out. The manifest is rewritten in place, its other text as it
/// was. Returns the commit it was pinned to before and the one it is now.
pub fn update(
    manifest: &Path,
    name: &str,
    reference: Option<&str>,
) -> Result<(String, String), Refused> {
    let libraries = read(manifest)?;
    let file = manifest.display().to_string();
    let text = crate::cache::read_to_string(manifest).unwrap_or_default();
    let Some((_, source)) = libraries.iter().find(|(known, _)| known == name) else {
        return Err(Refused {
            at: format!("{file}:1:1"),
            message: format!(
                "no library {name:?} here; it names {}",
                libraries
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        });
    };
    let Source::Git { url, rev: old, .. } = source else {
        return Err(Refused {
            at: place(&file, &text, name, None),
            message: format!("@{name} is a directory, not a git library: nothing to update"),
        });
    };
    let refused = |message: String| Refused {
        at: place(&file, &text, name, Some("rev")),
        message: format!("@{name}: {message}"),
    };
    let new = match reference {
        Some(rev) if is_commit(rev) => rev.to_owned(),
        _ => {
            let wanted = reference.unwrap_or("HEAD");
            let listed = git(None, &["ls-remote", url, wanted])
                .map_err(|error| refused(reading(url, &error)))?;
            let mut commits = listed.lines().filter_map(|line| {
                let (commit, named) = line.split_once('\t')?;
                // An annotated tag lists its commit again as `^{}`.
                Some((commit.to_owned(), named.ends_with("^{}")))
            });
            let all: Vec<_> = commits.by_ref().collect();
            all.iter()
                .find(|(_, peeled)| *peeled)
                .or_else(|| all.first())
                .map(|(commit, _)| commit.clone())
                .ok_or_else(|| refused(format!("{url} has no {wanted}")))?
        }
    };
    checkout(url, &new).map_err(refused)?;
    if new != *old {
        let quoted = format!("\"{old}\"");
        let at = text.find(&format!("\"{name}\"")).unwrap_or(0);
        let offset = text[at..]
            .find(&quoted)
            .map(|o| at + o)
            .ok_or_else(|| refused("cannot find its rev to rewrite".into()))?;
        let rewritten = format!(
            "{}\"{new}\"{}",
            &text[..offset],
            &text[offset + quoted.len()..]
        );
        fs::write(manifest, rewritten).map_err(|error| refused(error.to_string()))?;
    }
    Ok((old.clone(), new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_names_its_designs_by_their_root_sheets() {
        let dir = temp("designs");
        let manifest = dir.join("pathfinder.json");
        fs::write(
            &manifest,
            r#"{"designs": {"stand": "stand/plant.star", "bench": "bench.star"}, "libraries": {}}"#,
        )
        .unwrap();
        let designs = designs(&manifest).unwrap();
        assert_eq!(
            designs,
            vec![
                ("bench".to_owned(), dir.join("bench.star")),
                ("stand".to_owned(), dir.join("stand/plant.star")),
            ]
        );
        assert!(read(&manifest).unwrap().is_empty());
    }

    #[test]
    fn a_design_outside_the_project_or_not_a_sheet_is_refused_at_its_name() {
        let dir = temp("designs-refused");
        let manifest = dir.join("pathfinder.json");
        for (root, said) in [
            ("../other/plant.star", "is not inside the project"),
            ("plant.json", "is not a .star sheet"),
        ] {
            fs::write(
                &manifest,
                format!("{{\n  \"designs\": {{\"stand\": \"{root}\"}}\n}}"),
            )
            .unwrap();
            let refused = designs(&manifest).unwrap_err();
            assert!(refused.message.contains(said), "{}", refused.message);
            assert!(refused.at.ends_with(":2:15"), "{}", refused.at);
        }
        fs::write(&manifest, r#"{"designs": {"a b": "plant.star"}}"#).unwrap();
        assert!(designs(&manifest)
            .unwrap_err()
            .message
            .contains("letters, digits"));
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pf-sources-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_entry_is_a_directory_or_a_pinned_commit() {
        let dir = temp("forms");
        let manifest = dir.join("pathfinder.json");
        let rev = "0123456789abcdef0123456789abcdef01234567";
        fs::write(
            &manifest,
            format!(r#"{{"libraries": {{"hardware": "libraries/hardware", "parts": {{"git": "git@example.com:a/b.git", "rev": "{rev}", "path": "lib"}}}}}}"#),
        )
        .unwrap();
        let read: BTreeMap<_, _> = read(&manifest).unwrap().into_iter().collect();
        assert_eq!(
            read["hardware"],
            Source::Directory(dir.join("libraries/hardware"))
        );
        assert_eq!(
            read["parts"],
            Source::Git {
                url: "git@example.com:a/b.git".into(),
                rev: rev.into(),
                path: Some("lib".into())
            }
        );
    }

    #[test]
    fn a_refused_entry_names_its_manifest_line() {
        let dir = temp("refused");
        let manifest = dir.join("pathfinder.json");
        fs::write(
            &manifest,
            "{\"libraries\": {\n  \"parts\": {\"git\": \"x\",\n    \"rev\": \"main\"}\n}}",
        )
        .unwrap();
        let refused = read(&manifest).unwrap_err();
        assert_eq!(refused.at, format!("{}:3:5", manifest.display()));
        assert!(
            refused.message.contains("full id of a commit"),
            "{}",
            refused.message
        );
        assert!(
            refused
                .message
                .contains("pf library update parts --rev main"),
            "{}",
            refused.message
        );

        fs::write(&manifest, "{\"libraries\": {},\n \"extra\": 1}").unwrap();
        let refused = read(&manifest).unwrap_err();
        assert_eq!(refused.at, format!("{}:2:2", manifest.display()));
        fs::write(&manifest, "{\"libraries\": {\"parts\": {\"git\": \"x\", \"rev\": \"0123456789abcdef0123456789abcdef01234567\", \"path\": \"../up\"}}}").unwrap();
        assert!(read(&manifest)
            .unwrap_err()
            .message
            .contains("subdirectory"));
    }

    #[test]
    fn a_working_copy_named_locally_wins_by_name() {
        let dir = temp("local");
        let manifest = dir.join("pathfinder.json");
        fs::write(&manifest, r#"{"libraries": {"parts": {"git": "x", "rev": "0123456789abcdef0123456789abcdef01234567"}, "hardware": "hw"}}"#).unwrap();
        fs::write(
            dir.join(LOCAL_MANIFEST),
            r#"{"libraries": {"parts": "../parts"}}"#,
        )
        .unwrap();
        let named: BTreeMap<_, _> = named(&manifest).unwrap().into_iter().collect();
        assert_eq!(named["parts"], Source::Directory(dir.join("../parts")));
        assert_eq!(named["hardware"], Source::Directory(dir.join("hw")));
    }

    #[test]
    fn a_url_is_one_directory_name() {
        assert_eq!(
            key("git@github.com:vlust/pf-library.git"),
            "git_github.com_vlust_pf-library"
        );
        assert_eq!(
            key("https://github.com/vlust/pf-library"),
            "github.com_vlust_pf-library"
        );
    }
}
