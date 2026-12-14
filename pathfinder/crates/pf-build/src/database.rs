//! The parts of every library a project loads as one SQLite database, for
//! an agent choosing a part to ask with SQL instead of reading types one
//! by one. `pf library build` writes it.
//!
//! It holds what evaluating each library gives, the values the checks
//! read, not its source: a value a helper computed, one of the types a
//! function made, a landing defined once for many terminals. The tables are fixed and the
//! records open, so a library that states a new value needs no new
//! column: it is in `part` or `record`, read with `json_extract`.
//!
//! Every quantity is stated in one unit per kind, so one comparison holds
//! across libraries: lengths in mm, cross-sections in mm2 (a size in AWG
//! as the mm2 IEC 60947-1 pairs with it), and every other kind in its unit
//! with no prefix, V, A, W, Ω, F, H, Hz. A quantity whose unit was changed
//! keeps what the library wrote as `stated`. A value a library wrote as
//! text, `"9 A"`, stays text.
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::{Path, PathBuf};

use pf_aspects::{equivalent_area, Quantity};
use pf_eval::catalogue::{Defined, File, Kind, Library};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

/// The tables, as `.schema` prints them: each says what it holds.
pub const SCHEMA: &str = "\
CREATE TABLE compilation (
  -- A database is current only for this project and these source reads.
  compiler TEXT NOT NULL, dependencies JSON NOT NULL, overview TEXT NOT NULL
);
CREATE TABLE libraries (
  -- Each library the project loads, in the order a sheet's load() looks.
  name TEXT PRIMARY KEY,     -- as a sheet loads it: @pf, @parts, //lib
  root TEXT                  -- its directory on this machine
);
CREATE TABLE library_files (
  -- Includes empty files, in catalogue order.
  library TEXT REFERENCES libraries(name), file TEXT, PRIMARY KEY(library, file)
);
CREATE TABLE unreadable (
  -- Each library file that did not evaluate: none of its types is here.
  library TEXT, file TEXT, line INTEGER, error TEXT
);
CREATE TABLE types (
  -- Each type a library defines, as evaluated.
  id INTEGER PRIMARY KEY,
  name TEXT,                 -- its name in its file
  load TEXT,                 -- how a sheet loads it: load(\"@parts/abb.star\", \"AF09\")
  type TEXT,                 -- what a design calls it: its type name, a sheet's path
  what TEXT,                 -- component, conductor, cable, part, termination,
                             -- module, interface or function
  kind TEXT,                 -- the nearest word its type is under: contactor
  parent TEXT,               -- the type it is a child of: pf.Contactor3; a
                             -- function's, the type its types are under
  path TEXT,                 -- its type's ancestors and itself, from the root:
                             -- pf.Part/pf.Switchgear/pf.Contactor/abb.AF09;
                             -- under a type g: path LIKE g.path || '/%'
  introduces TEXT,           -- the word the type introduces: contactor
  maker TEXT,
  mpn TEXT,
  designation TEXT,
  series TEXT,
  made_by TEXT,              -- the library function that made it and its siblings
  made_by_source TEXT,       -- where that function is: @parts/abb.star:12
  usage TEXT,                -- how a sheet uses it, written from what it
                             -- evaluated to: its load(...) line and one call
                             -- passing exactly what it requires; a function's,
                             -- its docstring's example
  example TEXT,              -- a sheet in its library's tests/ that uses it:
                             -- a module's worked example
  source TEXT,               -- the line that defines it: @parts/abb.star:40
  datasheet TEXT,
  doc TEXT,
  part JSON,                 -- its part's values: json_extract(part, '$.width.value')
  record JSON,               -- all it says: $.type (ports, landing, sourced,
                             -- attributes, accessories) and $.aspects
  library TEXT, file TEXT, line INTEGER,
  summary TEXT,              -- first line as listed in the catalogue
  maker_chain JSON,          -- all makers, outermost first
  FOREIGN KEY(library, file) REFERENCES library_files(library, file)
);
CREATE TABLE aliases (
  alias TEXT, type INTEGER REFERENCES types(id), PRIMARY KEY(alias, type)
) WITHOUT ROWID;
CREATE TABLE search (
  type INTEGER PRIMARY KEY REFERENCES types(id),
  words TEXT, maker TEXT, kinds TEXT, peers TEXT, name TEXT
);
CREATE INDEX search_peers ON search(peers) WHERE peers IS NOT NULL;
CREATE INDEX types_parent ON types(parent);
CREATE INDEX types_factory ON types(library,file,name);
CREATE TABLE pictures (
  type INTEGER REFERENCES types(id),
  file TEXT                  -- relative to the library root
);
CREATE INDEX pictures_type ON pictures(type);
CREATE TABLE ports (
  -- Each port of a type, in its order.
  type INTEGER REFERENCES types(id),
  port TEXT,                 -- the parameter a sheet connects it by: a1
  pin TEXT,                  -- its marking on the part: A1
  domain TEXT,               -- electrical, fluidic, network, ...
  optional INTEGER,          -- 1 when it may be left open
  face TEXT,                 -- a jack's face: RJ45
  doc TEXT,
  conductors INTEGER,        -- the most conductors it takes, when it lands any
  landing JSON               -- what it takes, whole: forms, termination types, strip
);
CREATE TABLE parameters (
  -- Each parameter of a function that makes types, in its order.
  type INTEGER REFERENCES types(id),
  parameter TEXT,
  doc TEXT,
  \"default\" TEXT         -- its default as written, none when it has none
);
CREATE TABLE sizes (
  -- Each conductor size a port takes, a row per way an end is finished.
  type INTEGER REFERENCES types(id),
  pin TEXT,
  termination TEXT,          -- bare, ferrule, twin-ferrule, crimp, ...; null when
                             -- the port states sizes for any
  stranding TEXT,            -- solid, stranded or fine; null for any
  conductors INTEGER,        -- ends one termination takes: 2 in a twin ferrule
  min REAL,                  -- mm2; null when the port states no size
  max REAL,
  stated TEXT                -- as the library states it: 24 to 12 AWG
);
CREATE TABLE faces (
  -- Each mating face: what a connector mates with.
  type INTEGER REFERENCES types(id),
  arrangement TEXT, family TEXT, gender TEXT, role TEXT, key TEXT,
  mates_with JSON,           -- the faces it mates with: family/role/key
  pins JSON                  -- its ports' markings
);
CREATE TABLE unread (
  -- Each value a type's datasheet was not read for, and why.
  type INTEGER REFERENCES types(id),
  value TEXT, why TEXT
);
CREATE TABLE attributes (
  -- Each attribute and setting a type takes, its own and its parents'.
  type INTEGER REFERENCES types(id),
  attribute TEXT,
  sort TEXT,                 -- value, a value of the part; or setting, one of a use
  shape TEXT,                -- quantity, range, steps, pair, ratings, string, ...
  unit TEXT,                 -- a quantity's unit, as it is declared: A
  required INTEGER,          -- 1 when every part under its declaring type states it
  doc TEXT,
  declared TEXT,             -- the type that declares it: pf.Contactor
  state TEXT                 -- fixed, its part states it; unread, its datasheet
                             -- was not read for it; open, it states neither
);
CREATE INDEX types_file ON types(library, file);
CREATE INDEX types_kind ON types(kind);
CREATE INDEX types_path ON types(path);
CREATE INDEX attributes_type ON attributes(type);
CREATE INDEX types_mpn ON types(mpn);
CREATE INDEX ports_type ON ports(type);
CREATE INDEX sizes_type ON sizes(type);
";

/// A query that shows how the tables are read, printed with the schema:
/// the parts under a generic, its sub-generics' too, that take a ferrule
/// of 2.5 mm2.
pub const EXAMPLE: &str = "\
SELECT t.source, t.name, t.mpn, json_extract(t.part, '$.width.value') AS width_mm
FROM types g JOIN types t ON t.path LIKE g.path || '/%' JOIN sizes s ON s.type = t.id
WHERE g.type = 'pf.TerminalBlock' AND t.mpn IS NOT NULL
  AND s.termination = 'ferrule' AND 2.5 BETWEEN s.min AND s.max
GROUP BY t.id ORDER BY width_mm;";

/// The queries a type is read by: every part and function under it, and
/// what its parts state of each attribute it declares. `?1` is the type's
/// name, `pf.TerminalBlock`.
pub const UNDER: &str = "\
SELECT t.source, coalesce(t.type, t.name), t.what, t.kind, t.maker, t.mpn, t.usage
FROM types g JOIN types t ON t.path LIKE g.path || '/%'
WHERE g.type = ?1 AND (t.mpn IS NOT NULL OR t.what = 'function') ORDER BY t.path;";
pub const STATED: &str = "\
SELECT a.attribute, a.required, SUM(a.state = 'fixed') AS fixed, SUM(a.state = 'unread') AS unread,
  SUM(a.state = 'open') AS open
FROM types g JOIN types t ON t.path LIKE g.path || '/%' JOIN attributes a ON a.type = t.id
WHERE g.type = ?1 AND t.mpn IS NOT NULL AND a.sort = 'value'
GROUP BY a.attribute ORDER BY a.required DESC, open DESC;";

/// Where a project's database is: `out/library.sqlite` beside the
/// `pathfinder.json` it is a project by, where a build writes and nothing
/// is committed, and which no build clears.
pub fn path(project: &Path) -> PathBuf {
    let root = pf_eval::library_manifest(&project.join("_"))
        .and_then(|manifest| manifest.parent().map(Path::to_owned))
        .unwrap_or_else(|| project.to_owned());
    root.join("out").join("library.sqlite")
}

/// The same SQLite snapshot backs Explorer, CLI search and MCP. A project
/// can have a local //lib, and PF_STD can select another standard library.
fn compiler(project: &Path) -> Result<String, Box<dyn Error>> {
    let std = pf_eval::standard_root()?;
    Ok(pf_eval::cache::Key::new(&[
        project.as_os_str().as_encoded_bytes(),
        std.as_os_str().as_encoded_bytes(),
    ])
    .hex())
}

/// Record both file contents and directory listings, including absent files
/// such as the local manifest. Publish them atomically with the type rows.
pub fn compile(project: &Path) -> Result<Written, Box<dyn Error>> {
    let _reading = pf_eval::timing::span("libraries read");
    let project = project.canonicalize()?;
    let path = path(&project);
    std::fs::create_dir_all(path.parent().unwrap())?;
    let (libraries, dependencies) =
        pf_eval::cache::recording(|| pf_eval::catalogue::read_libraries(&project));
    write_with_inputs(
        &libraries?,
        &path,
        Some((&compiler(&project)?, &dependencies)),
    )
}

/// Read only records the formatter can inspect. The full catalogue
/// remains available for exports and Explorer.
#[derive(Clone, Copy)]
enum Selection<'a> {
    Find(&'a crate::finding::Query, bool),
    Show(&'a str, bool),
}

/// Exact aliases use the formatter’s Unicode lowercase conversion. For fuzzy queries the
/// index is a superset: ranking, ties, partial results and grouping still
/// belong to the same formatter used without a writable database.
fn candidates(
    tx: &rusqlite::Transaction,
    selection: Selection,
    groups: &mut BTreeMap<String, Vec<String>>,
) -> rusqlite::Result<BTreeSet<i64>> {
    use crate::finding::{normal, Query};
    let mut ids = BTreeSet::new();

    let fallback;
    let (query, json) = match selection {
        Selection::Find(q, json) => (q, json),
        Selection::Show(name, json) => {
            let mut statement = tx.prepare("SELECT type FROM aliases WHERE alias=?1")?;
            for row in statement.query_map([name.to_lowercase()], |r| r.get::<_, i64>(0))? {
                ids.insert(row?);
            }
            if !ids.is_empty() {
                let mut related = tx.prepare(
                    "SELECT child.id FROM types t JOIN types child ON child.parent=json_extract(t.record,'$.type.name') WHERE t.id=?1
                     UNION ALL SELECT f.id FROM types t JOIN types f ON f.library=t.library AND f.file=t.file
                         AND f.name=json_extract(t.record,'$.variant.factory') WHERE t.id=?1")?;
                let mut context = Vec::new();
                for id in &ids {
                    for row in related.query_map([id], |r| r.get::<_, i64>(0))? {
                        context.push(row?);
                    }
                }
                if !json {
                    let mut peers =
                        tx.prepare("SELECT name FROM search WHERE peers=?1 ORDER BY type")?;
                    for id in &ids {
                        let group: Option<String> =
                            tx.query_row("SELECT peers FROM search WHERE type=?1", [id], |row| {
                                row.get(0)
                            })?;
                        if let Some(key) = group {
                            if let std::collections::btree_map::Entry::Vacant(slot) =
                                groups.entry(key)
                            {
                                let members = peers
                                    .query_map([slot.key()], |r| r.get(0))?
                                    .collect::<Result<_, _>>()?;
                                slot.insert(members);
                            }
                        }
                    }
                }
                ids.extend(context);
                return Ok(ids);
            }
            fallback = Query {
                words: name.split_whitespace().map(str::to_owned).collect(),
                ..Default::default()
            };
            (&fallback, json)
        }
    };
    let words: Vec<_> = query.words.iter().map(|w| normal(w)).collect();
    let makers: Vec<_> = query.makers.iter().map(|w| w.to_lowercase()).collect();
    let kinds: Vec<_> = query.kinds.iter().map(|w| w.to_lowercase()).collect();
    let mut scan = tx.prepare("SELECT type, words, maker, kinds FROM search")?;
    let mut rows = scan.query([])?;

    while let Some(row) = rows.next()? {
        let field = |i: usize| row.get_ref(i)?.as_str().map_err(rusqlite::Error::from);
        let text = field(1)?;
        let maker = field(2)?;
        let tree = field(3)?;
        if makers.iter().any(|m| !maker.contains(m)) || kinds.iter().any(|k| !tree.contains(k)) {
            continue;
        }
        // Keep partial matches. The scorer explains missing terms when
        // no result matches every word.
        if words.is_empty() || words.iter().any(|w| text.contains(w.as_str())) {
            ids.insert(row.get::<_, i64>(0)?);
        }
    }
    if !json && ids.len() > 1 {
        include_groups(tx, &mut ids)?;
    }
    Ok(ids)
}

fn include_groups(tx: &rusqlite::Transaction, ids: &mut BTreeSet<i64>) -> rusqlite::Result<()> {
    // A heading compares the entire series even when only some rows match.
    let mut peers =
        tx.prepare("SELECT b.type FROM search a JOIN search b ON a.peers=b.peers WHERE a.type=?1")?;
    let mut seen = BTreeSet::new();
    for &id in ids.iter() {
        if !seen.contains(&id) {
            for other in peers.query_map([id], |r| r.get::<_, i64>(0))? {
                seen.insert(other?);
            }
        }
    }
    ids.extend(seen);
    Ok(())
}

fn selected(
    tx: &rusqlite::Transaction,
    selection: Selection,
    groups: &mut BTreeMap<String, Vec<String>>,
) -> Result<Vec<Library>, Box<dyn Error>> {
    let ids = candidates(tx, selection, groups)?;
    let mut types = tx.prepare("SELECT name, what, summary, line, type, record, maker_chain, usage, example, library, file FROM types WHERE id=?1")?;
    // IDs follow the insertion order of libraries, files and definitions.
    let mut libraries: Vec<Library> = Vec::new();
    for id in ids {
        let mut rows = types.query([id])?;
        let row = rows.next()?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let name: String = row.get(9)?;
        let path: String = row.get(10)?;
        if libraries.last().is_none_or(|l| l.name != name) {
            libraries.push(Library {
                name,
                root: PathBuf::new(),
                files: vec![],
            });
        }
        let files = &mut libraries.last_mut().unwrap().files;
        if files.last().is_none_or(|f| f.path != path) {
            files.push(File {
                path,
                defines: vec![],
                error: None,
                line: None,
                choices: vec![],
                names: vec![],
            });
        }
        files.last_mut().unwrap().defines.push(definition(row)?);
    }
    Ok(libraries)
}

fn current<T>(
    path: &Path,
    key: &str,
    read: &impl Fn(&rusqlite::Transaction) -> Result<T, Box<dyn Error>>,
) -> Result<Option<T>, Box<dyn Error>> {
    let _reading = pf_eval::timing::span("libraries read back");
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let tx = db.unchecked_transaction()?;
    let deps: String = tx.query_row(
        "SELECT dependencies FROM compilation WHERE compiler=?1",
        [key],
        |r| r.get(0),
    )?;
    let reads = serde_json::from_str::<pf_eval::cache::Reads>(&deps)?;
    if !reads.hold() {
        return Ok(None);
    }
    reads.include();
    read(&tx).map(Some)
}

fn all(tx: &rusqlite::Transaction) -> Result<Vec<Library>, Box<dyn Error>> {
    let mut libraries = vec![];
    let mut list = tx.prepare("SELECT name, root FROM libraries ORDER BY rowid")?;
    let mut rows = list.query([])?;
    while let Some(row) = rows.next()? {
        libraries.push(read_named(tx, Path::new(&row.get::<_, String>(1)?), row.get(0)?)?.library);
    }
    Ok(libraries)
}

/// Queries never require a preparatory build. If the project is read-only,
/// use the same evaluator without persisting the result.
pub fn catalogue(project: &Path) -> Result<Vec<Library>, Box<dyn Error>> {
    load(project, all, std::convert::identity)
}

pub fn overview(project: &Path) -> Result<String, Box<dyn Error>> {
    load(
        project,
        |tx| Ok(tx.query_row("SELECT overview FROM compilation", [], |row| row.get(0))?),
        |libraries| crate::finding::overview(&libraries),
    )
}

pub fn find(project: &Path, query: &crate::finding::Query) -> Result<String, Box<dyn Error>> {
    lookup(project, Selection::Find(query, false), |libraries, _| {
        crate::finding::find(libraries, query)
    })
}

pub fn find_json(project: &Path, query: &crate::finding::Query) -> Result<Value, Box<dyn Error>> {
    lookup(project, Selection::Find(query, true), |libraries, _| {
        crate::finding::find_json(libraries, query)
    })
}

pub fn show(project: &Path, name: &str) -> Result<String, Box<dyn Error>> {
    lookup(
        project,
        Selection::Show(name, false),
        |libraries, groups| crate::finding::show_with(libraries, name, groups),
    )
}

pub fn show_json(project: &Path, name: &str) -> Result<Value, Box<dyn Error>> {
    lookup(project, Selection::Show(name, true), |libraries, _| {
        crate::finding::show_json(libraries, name)
    })
}

fn lookup<T>(
    project: &Path,
    selection: Selection,
    render: impl Fn(&[Library], &BTreeMap<String, Vec<String>>) -> T,
) -> Result<T, Box<dyn Error>> {
    load(
        project,
        |tx| {
            let mut groups = BTreeMap::new();
            let libraries = selected(tx, selection, &mut groups)?;
            Ok(render(&libraries, &groups))
        },
        |libraries| render(&libraries, &BTreeMap::new()),
    )
}

fn load<T>(
    project: &Path,
    read: impl Fn(&rusqlite::Transaction) -> Result<T, Box<dyn Error>>,
    fallback: impl FnOnce(Vec<Library>) -> T,
) -> Result<T, Box<dyn Error>> {
    let project = project.canonicalize()?;
    let path = path(&project);
    let key = compiler(&project)?;
    if std::env::var("PF_CACHE").as_deref() != Ok("off") {
        if let Ok(Some(libraries)) = current(&path, &key, &read) {
            return Ok(libraries);
        }
    }
    match compile(&project) {
        Ok(_) => {
            if let Some(libraries) = current(&path, &key, &read)? {
                return Ok(libraries);
            }
        }
        Err(e)
            if e.downcast_ref::<std::io::Error>().is_some_and(|e| {
                matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
                )
            }) => {}
        Err(e) => return Err(e),
    }
    Ok(fallback(pf_eval::catalogue::libraries(&project)?))
}

/// What was written: how many types, and the files that did not read.
pub struct Written {
    pub types: usize,
    pub unreadable: Vec<String>,
}

/// Each word two types introduce under different parents, said once:
/// a word names one place in the tree across every library a project
/// loads, so `Part::is` asks one question of it.
pub fn clashes(libraries: &[Library]) -> Vec<String> {
    let mut brought: std::collections::BTreeMap<&str, Vec<(String, &str, String)>> =
        Default::default();
    for library in libraries {
        for file in &library.files {
            for defined in &file.defines {
                let Some(ty) = defined.record.as_ref().map(|r| &r["type"]) else {
                    continue;
                };
                if let (Some(word), Some(name)) = (ty["kind"].as_str(), ty["name"].as_str()) {
                    let at = match defined.line {
                        Some(line) => format!("{}/{}:{line}", library.name, file.path),
                        None => format!("{}/{}", library.name, file.path),
                    };
                    let parent = ty["parent"].as_str().unwrap_or("no parent").to_owned();
                    brought.entry(word).or_default().push((at, name, parent));
                }
            }
        }
    }
    let mut said = vec![];
    for (word, types) in brought {
        let parents: std::collections::BTreeSet<&str> =
            types.iter().map(|(_, _, p)| p.as_str()).collect();
        if parents.len() > 1 {
            let each: Vec<String> = (types.iter())
                .map(|(at, name, parent)| format!("{name} under {parent} at {at}"))
                .collect();
            said.push(format!(
                "the word {word:?} is introduced twice, {}: a word names one place in the tree; \
                 give one of them another word, or put it under the other",
                each.join(" and ")
            ));
        }
    }
    said
}

/// Write the database of `libraries` to `path`, replacing it whole: it is
/// written beside and moved into place, so a query never reads half of it.
/// A word two types introduce under different parents stops it.
pub fn write(libraries: &[Library], path: &Path) -> Result<Written, Box<dyn Error>> {
    write_with_inputs(libraries, path, None)
}

fn write_with_inputs(
    libraries: &[Library],
    path: &Path,
    inputs: Option<(&str, &pf_eval::cache::Reads)>,
) -> Result<Written, Box<dyn Error>> {
    let clashing = clashes(libraries);
    if !clashing.is_empty() {
        return Err(clashing.join("\n").into());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension(format!("sqlite.{}.partial", std::process::id()));
    let _ = std::fs::remove_file(&partial);
    let mut written = Written {
        types: 0,
        unreadable: vec![],
    };
    {
        let mut db = Connection::open(&partial)?;
        db.execute_batch(SCHEMA)?;
        let tx = db.transaction()?;
        if let Some((compiler, dependencies)) = inputs {
            tx.prepare_cached("INSERT INTO compilation VALUES (?1, ?2, ?3)")?
                .execute(params![
                    compiler,
                    serde_json::to_string(dependencies)?,
                    crate::finding::overview(libraries)
                ])?;
        }
        for library in libraries {
            tx.prepare_cached("INSERT INTO libraries VALUES (?1, ?2)")?
                .execute(params![library.name, library.root.to_string_lossy()])?;
            for file in &library.files {
                tx.prepare_cached("INSERT INTO library_files VALUES (?1, ?2)")?
                    .execute(params![library.name, file.path])?;
                if let Some(error) = &file.error {
                    tx.prepare_cached("INSERT INTO unreadable VALUES (?1, ?2, ?3, ?4)")?
                        .execute(params![library.name, file.path, file.line, error])?;
                    let at = match file.line {
                        Some(line) => format!("{}/{}:{line}", library.name, file.path),
                        None => format!("{}/{}", library.name, file.path),
                    };
                    written.unreadable.push(format!("{at}: {error}"));
                }
                for defined in &file.defines {
                    insert(&tx, library, &file.path, defined)?;
                    written.types += 1;
                }
            }
        }
        tx.commit()?;
    }
    std::fs::rename(&partial, path)?;
    Ok(written)
}

/// Keep pictures beside a packaged family. Flat files retain the original
/// picture tree. In both cases the public URL names the source and export.
pub fn picture_directory(file: &str, name: &str) -> PathBuf {
    let source = Path::new(file);
    if let Some(parent) = source
        .parent()
        .filter(|p| p.file_name() == source.file_stem())
    {
        return parent.join(name).join("pictures");
    }
    Path::new("pictures").join(file).join(name)
}

pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
}

pub struct Compiled {
    pub library: Library,
    pub pictures: std::collections::BTreeMap<String, Vec<String>>,
}

/// Open the explorer's catalogue, reusing a compilation only if the
/// compiler, source files and catalogue directory listings still match.
pub fn explorer(root: &Path) -> Result<Compiled, Box<dyn Error>> {
    let path = path(root);
    if std::env::var("PF_CACHE").as_deref() != Ok("off") {
        if let Ok(Some(library)) = current(&path, &compiler(root)?, &|tx| read_root(tx, root)) {
            return Ok(library);
        }
    }
    compile(root)?;
    read_library(&path, root)
}

/// Read a compiled catalogue for display, including files with no types.
/// Evaluation-only exports (names and choices) are already reflected in usage.
pub fn read_library(path: &Path, root: &Path) -> Result<Compiled, Box<dyn Error>> {
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let tx = db.unchecked_transaction()?;
    read_root(&tx, root)
}

fn read_root(tx: &rusqlite::Transaction, root: &Path) -> Result<Compiled, Box<dyn Error>> {
    let name: String = tx
        .query_row(
            "SELECT name FROM libraries WHERE root = ?1 ORDER BY rowid LIMIT 1",
            [root.to_string_lossy()],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| {
            format!(
                "{} must name itself in pathfinder.json under libraries",
                root.display()
            )
        })?;
    read_named(tx, root, name)
}

fn definition(row: &rusqlite::Row) -> Result<Defined, Box<dyn Error>> {
    Ok(Defined {
        name: row.get(0)?,
        kind: serde_json::from_value(Value::String(row.get(1)?))?,
        doc: row.get(2)?,
        line: row.get(3)?,
        id: row.get(4)?,
        record: row
            .get::<_, Option<String>>(5)?
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?,
        made_by: serde_json::from_str(&row.get::<_, String>(6)?)?,
        usage: row.get(7)?,
        example: row.get(8)?,
    })
}

fn read_named(
    tx: &rusqlite::Transaction,
    root: &Path,
    name: String,
) -> Result<Compiled, Box<dyn Error>> {
    let mut files = vec![];
    let mut listed = tx.prepare("SELECT f.file, u.error, u.line FROM library_files f LEFT JOIN unreadable u USING(library,file) WHERE f.library = ?1 ORDER BY f.rowid")?;
    let mut types = tx.prepare("SELECT name, what, summary, line, type, record, maker_chain, usage, example FROM types WHERE library = ?1 AND file = ?2 ORDER BY id")?;
    let mut entries = listed.query([&name])?;
    while let Some(entry) = entries.next()? {
        let path: String = entry.get(0)?;
        let mut rows = types.query(params![name, path])?;
        let mut defines = vec![];
        while let Some(row) = rows.next()? {
            defines.push(definition(row)?);
        }
        files.push(File {
            path,
            defines,
            error: entry.get(1)?,
            line: entry.get(2)?,
            choices: vec![],
            names: vec![],
        });
    }
    let mut pictures = std::collections::BTreeMap::<String, Vec<String>>::new();
    let mut query = tx.prepare("SELECT t.file || ':' || t.name, p.file FROM pictures p JOIN types t ON p.type=t.id WHERE t.library=?1 ORDER BY p.file")?;
    let mut rows = query.query([&name])?;
    while let Some(row) = rows.next()? {
        pictures.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(Compiled {
        library: Library {
            name,
            root: root.to_owned(),
            files,
        },
        pictures,
    })
}

fn insert(
    tx: &rusqlite::Transaction,
    catalogue: &Library,
    file: &str,
    defined: &Defined,
) -> rusqlite::Result<()> {
    let library = &catalogue.name;
    let raw = defined.record.as_ref().unwrap_or(&Value::Null);
    let indexed = Defined {
        name: defined.name.clone(),
        id: defined.id.clone(),
        doc: defined.doc.clone(),
        kind: defined.kind,
        line: defined.line,
        made_by: defined.made_by.clone(),
        record: defined.record.as_ref().map(canonical),
        usage: None,
        example: None,
    };
    let record = indexed.record.as_ref().unwrap_or(&Value::Null);
    let ty = &record["type"];
    let part = &record["aspects"]["part"];
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let source = match defined.line {
        Some(line) => format!("{library}/{file}:{line}"),
        None => format!("{library}/{file}"),
    };
    // A sheet is a module by its path; anything else a file defines is
    // loaded by its name.
    let load = match (&defined.kind, defined.line, &defined.id) {
        (Kind::Module, None, Some(id)) => format!("Module({id:?})"),
        _ => format!(
            "load(\"{library}/{file}\", {:?})",
            raw["variant"]["factory"].as_str().unwrap_or(&defined.name)
        ),
    };
    let made_by = defined.made_by.last();
    let json_text = |value: &Value| (!value.is_null()).then(|| value.to_string());
    // Where it stands in the tree: its ancestors' names and its own.
    let path = (ty["lineage"].as_array()).map(|names| {
        names
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("/")
    });
    tx.prepare_cached("INSERT INTO types (name, load, type, what, kind, parent, path, introduces, maker, mpn, \
         designation, series, made_by, made_by_source, usage, example, source, datasheet, doc, part, record, library, file, line, summary, maker_chain) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)")?.execute(params![
            defined.name,
            load,
            defined.id,
            defined.kind.as_str(),
            // A function's types are under its parent: its word is theirs.
            text(&part["kind"]).or_else(|| record["maker"]["kinds"].as_array()?.last()?.as_str().map(str::to_owned)),
            text(&ty["parent"]),
            path,
            text(&ty["kind"]),
            text(&part["manufacturer"]),
            text(&part["mpn"]),
            text(&part["designation"]),
            text(&part["series"]),
            made_by.map(|f| f.name.clone()),
            made_by.map(|f| match f.line {
                Some(line) => format!("{}:{line}", f.file),
                None => f.file.clone(),
            }),
            defined.usage,
            defined.example,
            source,
            text(&ty["datasheet"]).or_else(|| text(&part["datasheet"])),
            text(&ty["doc"])
                .or_else(|| text(&part["doc"]))
                .or_else(|| text(&record["maker"]["doc"]))
                .or_else(|| defined.doc.clone()),
            json_text(part),
            json_text(record),
            library, file, defined.line, defined.doc, json!(defined.made_by).to_string(),
        ],
    )?;
    let id = tx.last_insert_rowid();
    let mut alias = tx.prepare_cached("INSERT OR IGNORE INTO aliases VALUES (?1, ?2)")?;
    for name in [
        Some(defined.name.as_str()),
        defined.id.as_deref(),
        part["mpn"].as_str(),
        part["designation"].as_str(),
    ]
    .into_iter()
    .flatten()
    {
        alias.execute(params![name.to_lowercase(), id])?;
    }
    // Index the same canonical quantities that a query reads back.
    let (words, kinds, peers) = crate::finding::search_fields(library, file, &indexed);
    tx.prepare_cached("INSERT INTO search VALUES (?1,?2,?3,?4,?5,?6)")?
        .execute(params![
            id,
            words,
            part["manufacturer"].as_str().unwrap_or("").to_lowercase(),
            kinds,
            peers,
            defined.name
        ])?;
    let directory = catalogue.root.join(picture_directory(file, &defined.name));
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.starts_with('.')
            && is_picture(&entry.path())
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            tx.prepare_cached("INSERT INTO pictures VALUES (?1,?2)")?
                .execute(params![
                    id,
                    format!("pictures/{file}/{}/{name}", defined.name)
                ])?;
        }
    }
    ports(tx, id, &raw["type"])?;
    for parameter in raw["maker"]["parameters"].as_array().into_iter().flatten() {
        tx.prepare_cached("INSERT INTO parameters VALUES (?1, ?2, ?3, ?4)")?
            .execute(params![
                id,
                text(&parameter["name"]),
                text(&parameter["doc"]),
                text(&parameter["default"])
            ])?;
    }
    let aspects = &record["aspects"];
    let mut faces = vec![];
    if aspects["mating"].is_object() {
        faces.push(&aspects["mating"]);
        faces.extend(aspects["mating"]["faces"].as_array().into_iter().flatten());
    }
    for face in faces
        .into_iter()
        .filter(|f| f["arrangement"].is_string() || f["family"].is_string())
    {
        tx.prepare_cached("INSERT INTO faces VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
            .execute(params![
                id,
                text(&face["arrangement"]),
                text(&face["family"]),
                text(&face["gender"]),
                text(&face["role"]),
                text(&face["key"]),
                json_text(&face["mates_with"]),
                json_text(&face["ports"]),
            ])?;
    }
    let unread = ty["sourced"]["unread"].as_object();
    for (value, why) in unread.into_iter().flatten() {
        tx.prepare_cached("INSERT INTO unread VALUES (?1, ?2, ?3)")?
            .execute(params![id, value, why.as_str().unwrap_or_default()])?;
    }
    for (name, attribute) in raw["type"]["attributes"].as_object().into_iter().flatten() {
        let state = if part.get(name).is_some() {
            "fixed"
        } else if unread.is_some_and(|u| u.contains_key(name)) {
            "unread"
        } else {
            "open"
        };
        let shape = &attribute["shape"];
        tx.prepare_cached("INSERT INTO attributes VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?
            .execute(params![
                id,
                name,
                text(&attribute["sort"]),
                text(&shape["shape"]),
                text(&shape["unit"]),
                attribute["required"] == true,
                text(&attribute["doc"]),
                text(&attribute["declared"]),
                state,
            ])?;
    }
    Ok(())
}

/// A type's ports, and the sizes each takes, from its type record as the
/// library states it.
fn ports(tx: &rusqlite::Transaction, id: i64, ty: &Value) -> rusqlite::Result<()> {
    let empty = Map::new();
    let ports = ty["ports"].as_object().unwrap_or(&empty);
    let landing = ty["landing"].as_object().unwrap_or(&empty);
    let mut pins: Vec<&str> = match ty["port_order"].as_array() {
        Some(order) => order.iter().filter_map(Value::as_str).collect(),
        None => ports.keys().map(String::as_str).collect(),
    };
    for pin in ports.keys().chain(landing.keys()) {
        if !pins.contains(&pin.as_str()) {
            pins.push(pin);
        }
    }
    for pin in pins {
        let port = &ports.get(pin).cloned().unwrap_or(Value::Null);
        let land = landing.get(pin);
        // A marking that is a name is its own parameter, and the record
        // leaves it out.
        let named = (pin.chars().next()).is_some_and(|c| c.is_alphabetic() || c == '_')
            && pin.chars().all(|c| c.is_alphanumeric() || c == '_');
        let parameter = (port["parameter"].as_str()).or(named.then_some(pin));
        tx.prepare_cached("INSERT INTO ports VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?
            .execute(params![
                id,
                parameter,
                pin,
                port["domain"].as_str(),
                port["optional"] == true,
                port.pointer("/jack/face/name").and_then(Value::as_str),
                port["doc"].as_str(),
                land.map(capacity),
                land.map(|l| canonical(l).to_string()),
            ])?;
        for row in land.map(sizes).unwrap_or_default() {
            tx.prepare_cached("INSERT INTO sizes VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
                .execute(params![
                    id,
                    pin,
                    row.termination,
                    row.stranding,
                    row.conductors,
                    row.min,
                    row.max,
                    row.stated
                ])?;
        }
    }
    Ok(())
}

/// The most conductors a landing takes: its separate ones, or the most
/// one of its forms puts in.
fn capacity(landing: &Value) -> i64 {
    (landing["forms"].as_array().into_iter().flatten())
        .filter_map(|form| form["conductors"].as_i64())
        .fold(landing["conductors"].as_i64().unwrap_or(1), i64::max)
}

/// One accepted size of one way of finishing an end.
#[derive(Debug, PartialEq)]
struct SizeRow {
    termination: Option<String>,
    stranding: Option<String>,
    conductors: i64,
    min: Option<f64>,
    max: Option<f64>,
    stated: Option<String>,
}

/// What a landing takes, a row per size of each form: the sizes it states
/// for any form, each form's own, and the contact a connector brings. A
/// form that states no size takes those the landing does, as the choice of
/// a termination reads it.
fn sizes(landing: &Value) -> Vec<SizeRow> {
    let own = landing["gauge"].as_array().cloned().unwrap_or_default();
    let mut rows = vec![];
    let mut add =
        |termination: Option<&str>, stranding: Option<&str>, conductors, gauge: &[Value]| {
            let row = |min, max, stated| SizeRow {
                termination: termination.map(str::to_owned),
                stranding: stranding.map(str::to_owned),
                conductors,
                min,
                max,
                stated,
            };
            if gauge.is_empty() {
                rows.push(row(None, None, None));
            }
            for size in gauge {
                let ends: Vec<&Value> = match size["range"].as_array() {
                    Some(range) => range.iter().collect(),
                    None => vec![&size["size"]],
                };
                let areas: Vec<f64> = ends.iter().filter_map(|q| area(q)).collect();
                let (min, max) = match areas[..] {
                    [one] => (Some(one), Some(one)),
                    [a, b] => (Some(a.min(b)), Some(a.max(b))),
                    _ => (None, None),
                };
                rows.push(row(min, max, stated(&ends)));
            }
        };
    let forms = landing["forms"].as_array().cloned().unwrap_or_default();
    let contact = &landing["contact"];
    // A port that states nothing it takes is still a row, with no size.
    if !own.is_empty() || (forms.is_empty() && !contact.is_object()) {
        let conductors = landing["conductors"].as_i64().unwrap_or(1);
        add(None, None, conductors, &own);
    }
    for form in &forms {
        let gauge = form["gauge"].as_array().cloned().unwrap_or_default();
        add(
            form["termination"].as_str(),
            form["stranding"].as_str(),
            form["conductors"].as_i64().unwrap_or(1),
            if gauge.is_empty() { &own } else { &gauge },
        );
    }
    if contact.is_object() {
        let gauge = contact["gauge"].as_array().cloned().unwrap_or_default();
        add(contact["termination"].as_str(), None, 1, &gauge);
    }
    rows
}

/// A size as a cross-section in mm2.
fn area(quantity: &Value) -> Option<f64> {
    equivalent_area(&serde_json::from_value::<Quantity>(quantity.clone()).ok()?)
}

/// Sizes as the library states them: `0.14 to 2.5 mm2`, `24 to 12 AWG`.
fn stated(ends: &[&Value]) -> Option<String> {
    let unit = ends.first()?["unit"].as_str()?;
    let values: Vec<String> = (ends.iter()).map(|q| q["value"].to_string()).collect();
    Some(format!("{} {unit}", values.join(" to ")))
}

/// A record with every quantity in the unit of its kind; one whose unit
/// changed keeps what was written as `stated`. A unit no kind knows is
/// left as it is.
fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            if let (Some(number), Some(unit)) = (
                map.get("value").and_then(Value::as_f64),
                map.get("unit").and_then(Value::as_str),
            ) {
                let base = if unit == "AWG" {
                    area(value).map(|mm2| (mm2, "mm2"))
                } else {
                    pf_eval::base_unit(number, unit)
                };
                if let Some((number, base)) = base.filter(|(_, base)| *base != unit) {
                    let mut out = map.clone();
                    out.insert("value".into(), json!(number));
                    out.insert("unit".into(), json!(base));
                    out.insert("stated".into(), json!(format!("{} {unit}", map["value"])));
                    return Value::Object(out);
                }
                return value.clone();
            }
            Value::Object(
                (map.iter())
                    .map(|(key, value)| (key.clone(), canonical(value)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quantity_is_stated_in_the_unit_of_its_kind() {
        assert_eq!(
            canonical(
                &json!({"gauge": {"value": 24, "unit": "AWG"}, "r": [{"value": 14.7, "unit": "kΩ"}],
                "width": {"value": 45, "unit": "mm"}, "torque": {"value": 1.25, "unit": "Nm"}})
            ),
            json!({"gauge": {"value": 0.2, "unit": "mm2", "stated": "24 AWG"},
                "r": [{"value": 14700.0, "unit": "Ω", "stated": "14.7 kΩ"}],
                "width": {"value": 45, "unit": "mm"}, "torque": {"value": 1.25, "unit": "Nm"}})
        );
    }

    #[test]
    fn a_landing_is_a_row_per_size_of_each_way_an_end_is_finished() {
        let mm2 = |v: f64| json!({"value": v, "unit": "mm2"});
        let awg = |v: i64| json!({"value": v, "unit": "AWG"});
        // Bare when solid, with the landing's sizes; in a ferrule when
        // fine, its own; two in a twin ferrule.
        let landing = json!({
            "conductors": 1,
            "gauge": [{"range": [awg(24), awg(12)]}],
            "forms": [
                {"termination": "bare", "stranding": "solid"},
                {"termination": "ferrule", "stranding": "fine", "gauge": [{"range": [mm2(0.14), mm2(2.5)]}]},
                {"termination": "twin-ferrule", "conductors": 2, "gauge": [{"size": mm2(0.5)}]},
            ],
        });
        let row = |termination: Option<&str>,
                   stranding: Option<&str>,
                   conductors,
                   min,
                   max,
                   stated: &str| SizeRow {
            termination: termination.map(str::to_owned),
            stranding: stranding.map(str::to_owned),
            conductors,
            min: Some(min),
            max: Some(max),
            stated: Some(stated.to_owned()),
        };
        assert_eq!(
            sizes(&landing),
            [
                row(None, None, 1, 0.2, 4.0, "24 to 12 AWG"),
                row(Some("bare"), Some("solid"), 1, 0.2, 4.0, "24 to 12 AWG"),
                row(
                    Some("ferrule"),
                    Some("fine"),
                    1,
                    0.14,
                    2.5,
                    "0.14 to 2.5 mm2"
                ),
                row(Some("twin-ferrule"), None, 2, 0.5, 0.5, "0.5 mm2"),
            ]
        );
        assert_eq!(capacity(&landing), 2);
    }
}
