//! Two designs compared record by record, field by field: what a change to
//! the sheets or to the library did to what they build. `pf_ir::diff` says
//! which records changed; this says how, and reads each design as the JSON
//! it was written as, so a design.json from another version compares too.

use std::collections::BTreeMap;

use serde_json::Value;

/// One way two designs differ, by record kind and id: a record only one of
/// them has, or one field (an object's key, for `attributes`, `aspects` and
/// the rest) with its value in each.
#[derive(Debug, Clone, PartialEq)]
pub enum Difference {
    Only {
        kind: &'static str,
        id: String,
        side: Side,
    },
    Field {
        kind: &'static str,
        id: String,
        field: String,
        old: Value,
        new: Value,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Old,
    New,
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Difference::Only { kind, id, side } => {
                let side = match side {
                    Side::Old => "old",
                    Side::New => "new",
                };
                write!(f, "{kind} {id}: only in {side}")
            }
            Difference::Field {
                kind,
                id,
                field,
                old,
                new,
            } => write!(f, "{kind} {id}: {field}: {old} -> {new}"),
        }
    }
}

/// The record kinds a design.json holds, each with the field that is its
/// id, in the order they are compared and listed. Types are a map by name.
const KINDS: [(&str, &str, Option<&str>); 5] = [
    ("instance", "instances", Some("path")),
    ("port", "ports", Some("id")),
    ("net", "nets", Some("id")),
    ("connection", "connections", Some("id")),
    ("type", "types", None),
];

fn records<'a>(design: &'a Value, key: &str, id: Option<&str>) -> BTreeMap<String, &'a Value> {
    match (design.get(key), id) {
        (Some(Value::Array(list)), Some(id)) => (list.iter())
            .filter_map(|record| Some((record.get(id)?.as_str()?.to_owned(), record)))
            .collect(),
        (Some(Value::Object(map)), None) => map
            .iter()
            .map(|(name, record)| (name.clone(), record))
            .collect(),
        _ => BTreeMap::new(),
    }
}

/// Every difference between two designs: instances, ports, nets,
/// connections (whose ends carry their terminations) and types, each by id.
/// A field whose value is an object is compared key by key, so one changed
/// attribute is one difference.
pub fn differences(old: &Value, new: &Value) -> Vec<Difference> {
    let mut out = vec![];
    for (kind, key, id) in KINDS {
        let (before, after) = (records(old, key, id), records(new, key, id));
        let mut ids: Vec<&String> = before.keys().chain(after.keys()).collect();
        ids.sort();
        ids.dedup();
        for id in ids {
            match (before.get(id), after.get(id)) {
                (Some(a), Some(b)) if a != b => fields(kind, id, a, b, &mut out),
                (Some(_), None) => out.push(Difference::Only {
                    kind,
                    id: id.clone(),
                    side: Side::Old,
                }),
                (None, Some(_)) => out.push(Difference::Only {
                    kind,
                    id: id.clone(),
                    side: Side::New,
                }),
                _ => {}
            }
        }
    }
    out
}

fn fields(kind: &'static str, id: &str, a: &Value, b: &Value, out: &mut Vec<Difference>) {
    let empty = serde_json::Map::new();
    let object = |v: &Value| v.as_object().cloned().unwrap_or_default();
    let (a, b) = (object(a), object(b));
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let (x, y) = (
            a.get(key).unwrap_or(&Value::Null),
            b.get(key).unwrap_or(&Value::Null),
        );
        if x == y {
            continue;
        }
        let mut field = |field: String, old: &Value, new: &Value| {
            out.push(Difference::Field {
                kind,
                id: id.to_owned(),
                field,
                old: old.clone(),
                new: new.clone(),
            })
        };
        if x.is_object() || y.is_object() {
            let (x, y) = (
                x.as_object().unwrap_or(&empty),
                y.as_object().unwrap_or(&empty),
            );
            let mut subs: Vec<&String> = x.keys().chain(y.keys()).collect();
            subs.sort();
            subs.dedup();
            for sub in subs {
                let (p, q) = (
                    x.get(sub).unwrap_or(&Value::Null),
                    y.get(sub).unwrap_or(&Value::Null),
                );
                if p != q {
                    field(format!("{key}.{sub}"), p, q);
                }
            }
        } else {
            field(key.clone(), x, y);
        }
    }
}
