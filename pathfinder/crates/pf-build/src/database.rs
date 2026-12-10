//! The parts of every library a project loads as one SQLite database, for
//! an agent choosing a part to ask with SQL instead of reading types one
//! by one. `pf library build` writes it.
//!
//! It holds what evaluating each library gives, the values the checks
//! read, not its source: a value a helper computed, a family's member, a
//! landing defined once for many terminals. The tables are fixed and the
//! records open, so a library that states a new value needs no new
//! column: it is in `part` or `record`, read with `json_extract`.
//!
//! Every quantity is stated in one unit per kind, so one comparison holds
//! across libraries: lengths in mm, cross-sections in mm2 (a size in AWG
//! as the mm2 IEC 60947-1 pairs with it), and every other kind in its unit
//! with no prefix, V, A, W, Ω, F, H, Hz. A quantity whose unit was changed
//! keeps what the library wrote as `stated`. A value a library wrote as
//! text, `"9 A"`, stays text.
use std::error::Error;
use std::path::{Path, PathBuf};

use pf_aspects::{equivalent_area, Quantity};
use pf_eval::catalogue::{Defined, Kind, Library};
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

/// The tables, as `.schema` prints them: each says what it holds.
pub const SCHEMA: &str = "\
CREATE TABLE libraries (
  -- Each library the project loads, in the order a sheet's load() looks.
  name TEXT PRIMARY KEY,     -- as a sheet loads it: @pf, @parts, //lib
  root TEXT                  -- its directory on this machine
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
  kind TEXT,                 -- its part's kind: contactor, terminal, wire, ...
  maker TEXT,
  mpn TEXT,
  designation TEXT,
  series TEXT,
  family TEXT,               -- the library function that made it and its siblings
  family_source TEXT,        -- where that function is: @parts/abb.star:12
  source TEXT,               -- the line that defines it: @parts/abb.star:40
  datasheet TEXT,
  doc TEXT,
  part JSON,                 -- its part's values: json_extract(part, '$.width.value')
  record JSON                -- all it says: $.type (ports, landing, sourced,
                             -- attributes, accessories) and $.aspects
);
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
CREATE INDEX types_kind ON types(kind);
CREATE INDEX types_mpn ON types(mpn);
CREATE INDEX ports_type ON ports(type);
CREATE INDEX sizes_type ON sizes(type);
";

/// A query that shows how the tables are read, printed with the schema.
pub const EXAMPLE: &str = "\
SELECT t.source, t.name, t.mpn, json_extract(t.part, '$.width.value') AS width_mm
FROM types t JOIN sizes s ON s.type = t.id
WHERE t.kind LIKE '%terminal-block%' AND s.termination = 'ferrule' AND 2.5 BETWEEN s.min AND s.max
GROUP BY t.id ORDER BY width_mm;";

/// Where a project's database is: `out/library.sqlite` beside the
/// `pathfinder.json` it is a project by, where a build writes and nothing
/// is committed, and which no build clears.
pub fn path(project: &Path) -> PathBuf {
    let root = pf_eval::library_manifest(&project.join("_"))
        .and_then(|manifest| manifest.parent().map(Path::to_owned))
        .unwrap_or_else(|| project.to_owned());
    root.join("out").join("library.sqlite")
}

/// What was written: how many types, and the files that did not read.
pub struct Written {
    pub types: usize,
    pub unreadable: Vec<String>,
}

/// Write the database of `libraries` to `path`, replacing it whole: it is
/// written beside and moved into place, so a query never reads half of it.
pub fn write(libraries: &[Library], path: &Path) -> Result<Written, Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("sqlite.partial");
    let _ = std::fs::remove_file(&partial);
    let mut written = Written {
        types: 0,
        unreadable: vec![],
    };
    {
        let mut db = Connection::open(&partial)?;
        db.execute_batch(SCHEMA)?;
        let tx = db.transaction()?;
        for library in libraries {
            tx.execute(
                "INSERT INTO libraries VALUES (?1, ?2)",
                params![library.name, library.root.to_string_lossy()],
            )?;
            for file in &library.files {
                if let Some(error) = &file.error {
                    tx.execute(
                        "INSERT INTO unreadable VALUES (?1, ?2, ?3, ?4)",
                        params![library.name, file.path, file.line, error],
                    )?;
                    let at = match file.line {
                        Some(line) => format!("{}/{}:{line}", library.name, file.path),
                        None => format!("{}/{}", library.name, file.path),
                    };
                    written.unreadable.push(format!("{at}: {error}"));
                }
                for defined in &file.defines {
                    insert(&tx, &library.name, &file.path, defined)?;
                    written.types += 1;
                }
            }
        }
        tx.commit()?;
    }
    std::fs::rename(&partial, path)?;
    Ok(written)
}

fn insert(
    tx: &rusqlite::Transaction,
    library: &str,
    file: &str,
    defined: &Defined,
) -> rusqlite::Result<()> {
    let raw = defined.record.clone().unwrap_or(Value::Null);
    let record = canonical(&raw);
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
        _ => format!("load(\"{library}/{file}\", {:?})", defined.name),
    };
    let family = defined.family.last();
    let json_text = |value: &Value| (!value.is_null()).then(|| value.to_string());
    tx.execute(
        "INSERT INTO types (name, load, type, what, kind, maker, mpn, designation, series, \
         family, family_source, source, datasheet, doc, part, record) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            defined.name,
            load,
            defined.id,
            defined.kind.as_str(),
            text(&part["kind"]),
            text(&part["manufacturer"]),
            text(&part["mpn"]),
            text(&part["designation"]),
            text(&part["series"]),
            family.map(|f| f.name.clone()),
            family.map(|f| match f.line {
                Some(line) => format!("{}:{line}", f.file),
                None => f.file.clone(),
            }),
            source,
            text(&ty["datasheet"]).or_else(|| text(&part["datasheet"])),
            text(&ty["doc"])
                .or_else(|| text(&part["doc"]))
                .or_else(|| defined.doc.clone()),
            json_text(part),
            json_text(&record),
        ],
    )?;
    let id = tx.last_insert_rowid();
    ports(tx, id, &raw["type"])?;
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
        tx.execute(
            "INSERT INTO faces VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                text(&face["arrangement"]),
                text(&face["family"]),
                text(&face["gender"]),
                text(&face["role"]),
                text(&face["key"]),
                json_text(&face["mates_with"]),
                json_text(&face["ports"]),
            ],
        )?;
    }
    for (value, why) in ty["sourced"]["unread"].as_object().into_iter().flatten() {
        tx.execute(
            "INSERT INTO unread VALUES (?1, ?2, ?3)",
            params![id, value, why.as_str().unwrap_or_default()],
        )?;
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
        tx.execute(
            "INSERT INTO ports VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                parameter,
                pin,
                port["domain"].as_str(),
                port["optional"] == true,
                port.pointer("/jack/face/name").and_then(Value::as_str),
                port["doc"].as_str(),
                land.map(capacity),
                land.map(|l| canonical(l).to_string()),
            ],
        )?;
        for row in land.map(sizes).unwrap_or_default() {
            tx.execute(
                "INSERT INTO sizes VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    pin,
                    row.termination,
                    row.stranding,
                    row.conductors,
                    row.min,
                    row.max,
                    row.stated
                ],
            )?;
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
