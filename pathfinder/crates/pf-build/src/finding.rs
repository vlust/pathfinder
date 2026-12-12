//! Finding a part in the libraries a project loads, read as an agent reads
//! it: `pf library` says what there is by kind, `pf library find` lists
//! what a search finds one line a type, best first, with the types one
//! function made together, and `pf library show` reads one type whole.
//!
//! Everything here is derived from what each type states: where it stands
//! in the tree of types, its part's maker and values, and the function the
//! evaluator recorded it was made by (`made_by()`). A library writes
//! nothing for it.
use std::collections::{BTreeMap, BTreeSet};

use pf_eval::catalogue::{Defined, Generic, Library};
use serde_json::{json, Map, Value};

/// What a search asks for: words every type found must hold, and the kinds
/// and makers it must be among.
#[derive(Debug, Default, Clone)]
pub struct Query {
    pub words: Vec<String>,
    /// A word of the tree, `contactor`, or a type's name, `pf.Contactor3`:
    /// every type and function under it; or what a library type is,
    /// `cable`, `interface`, `function`.
    pub kinds: Vec<String>,
    /// A part's maker, or a part of the name, `phoenix`.
    pub makers: Vec<String>,
    /// Every type found, however faintly, on as many lines as it takes.
    pub all: bool,
}

/// One type of one library.
struct Entry<'a> {
    library: &'a str,
    file: &'a str,
    defined: &'a Defined,
}

impl<'a> Entry<'a> {
    /// Expand the selected variant only. Search never copies every pin map.
    fn expanded(&self, all: &[Entry]) -> Option<Defined> {
        let variant = self.record()?.get("variant")?;
        let factory = variant["factory"].as_str()?;
        let source = all.iter().find(|e| {
            e.library == self.library && e.file == self.file && e.defined.name == factory
        })?;
        let profile = &source.record()?["profiles"][variant["profile"].as_str()?];
        let mut defined = self.defined.clone();
        let data = defined.record.as_mut()?;
        for key in ["type", "aspects"] {
            if let Some(fields) = profile[key].as_object() {
                let target = data[key].as_object_mut()?;
                for (field, v) in fields {
                    target.entry(field).or_insert_with(|| v.clone());
                }
            }
        }
        data["takes"] = profile["takes"].clone();
        Some(defined)
    }

    fn record(&self) -> Option<&'a Value> {
        self.defined.record.as_ref()
    }
    fn part(&self) -> Option<&'a Map<String, Value>> {
        self.record()?.pointer("/aspects/part")?.as_object()
    }
    fn field(&self, key: &str) -> Option<&'a str> {
        self.part()?.get(key)?.as_str()
    }
    /// Its part's kind, or what it is as a library type.
    /// Its word: its part's, a function's the word of the type its types
    /// are under, else what the catalogue says it is.
    fn kind(&self) -> &'a str {
        (self.field("kind"))
            .or_else(|| {
                self.record()?
                    .pointer("/maker/kinds")?
                    .as_array()?
                    .last()?
                    .as_str()
            })
            .unwrap_or_else(|| self.defined.kind.as_str())
    }
    fn at(&self) -> String {
        match self.defined.line {
            Some(line) => format!("{}/{}:{line}", self.library, self.file),
            None => format!("{}/{}", self.library, self.file),
        }
    }
    /// Its whole doc: the type's own, else the first line the catalogue read.
    fn doc(&self) -> Option<&'a str> {
        (self.record())
            .and_then(|r| {
                r.pointer("/type/doc")
                    .or_else(|| r.pointer("/aspects/part/doc"))
            })
            .and_then(Value::as_str)
            .or(self.defined.doc.as_deref())
    }
    /// The maker and part number, as a reader orders it.
    fn made(&self) -> String {
        [self.field("manufacturer"), self.field("mpn")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }
    /// What a search reads, each with how much a word found there weighs:
    /// what it is, its kind, most, and its names and part number; its
    /// maker, series, the function that made it and its designation next,
    /// its values, its doc, and where it is least.
    fn searched(&self) -> Vec<(u32, String)> {
        let mut fields = vec![];
        let mut add = |weight, text: &str| {
            if !text.is_empty() {
                fields.push((weight, normal(text)));
            }
        };
        add(10, &self.defined.name);
        add(10, self.defined.id.as_deref().unwrap_or(""));
        add(10, self.field("mpn").unwrap_or(""));
        add(12, self.kind());
        add(8, self.defined.kind.as_str());
        // A maker's designation is often a sentence of ratings: worth a
        // value more, not a name.
        add(6, self.field("designation").unwrap_or(""));
        add(6, self.field("manufacturer").unwrap_or(""));
        add(6, self.field("series").unwrap_or(""));
        for generic in &self.defined.made_by {
            add(6, &generic.name);
        }
        for (key, value) in self.part().into_iter().flatten() {
            if !IDENTITY.contains(&key.as_str()) {
                if let Some(shown) = shown(value) {
                    add(4, &format!("{key} {shown}"));
                }
            }
        }
        // How it mates and what its jacks are: an M12 socket is found by
        // its face, a cord by its ends.
        let record = self.record();
        let mut faces = vec![];
        if let Some(mating) = record.and_then(|r| r.pointer("/aspects/mating")) {
            faces.push(mating);
            faces.extend(mating["faces"].as_array().into_iter().flatten());
        }
        for face in faces {
            for key in ["arrangement", "family", "gender", "role", "key"] {
                if let Some(text) = face[key].as_str() {
                    add(4, text);
                }
            }
        }
        let ports = record.and_then(|r| r.pointer("/type/ports"));
        for port in ports
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(_, p)| p)
        {
            if let Some(face) = port.pointer("/jack/face/name").and_then(Value::as_str) {
                add(4, face);
            }
            if let Some(doc) = port["doc"].as_str() {
                add(1, doc);
            }
        }
        add(2, self.doc().unwrap_or(""));
        add(1, self.library);
        add(1, self.file);
        add(
            1,
            (record.and_then(|r| r.pointer("/type/datasheet")))
                .and_then(Value::as_str)
                .unwrap_or(""),
        );
        fields
    }
    /// How well it holds `words`: per word, the weight of the field that
    /// holds it best, twice that where the word is a whole word of it, and
    /// half the sum for what is no part, a function or an interface, since
    /// a search is for a part; and the words none of its fields holds.
    fn score<'w>(&self, words: &'w [String]) -> (u32, Vec<&'w str>) {
        let fields = self.searched();
        let mut score = 0;
        let mut lacks = vec![];
        for word in words {
            let best = (fields.iter())
                .filter(|(_, text)| text.contains(word.as_str()))
                .map(|(weight, text)| {
                    let whole = tokens(text).any(|token| token == word);
                    weight * if whole { 2 } else { 1 }
                })
                .max();
            match best {
                Some(best) => score += best,
                None => lacks.push(word.as_str()),
            }
        }
        // What is no part weighs half, but for a function that makes the
        // types of its parent: a sheet places what it makes.
        if self.part().is_none() && self.record().and_then(|r| r.get("maker")).is_none() {
            score /= 2;
        }
        (score, lacks)
    }
    /// The words of the tree it is under, the most general first: `part`,
    /// `switchgear`, `contactor`; a function's, those of the type its
    /// types are under. Empty for what is no part.
    fn kinds(&self) -> Vec<&'a str> {
        (self.part().and_then(|part| part.get("kinds")?.as_array()))
            .or_else(|| self.record()?.pointer("/maker/kinds")?.as_array())
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }
    /// The names of the types it is under and its own, from the root.
    fn lineage(&self) -> Vec<&'a str> {
        (self
            .record()
            .and_then(|r| r.pointer("/type/lineage")?.as_array()))
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
    }
    /// Its type record's name, `pf.Contactor3`, which a child names as its
    /// parent.
    fn type_name(&self) -> Option<&'a str> {
        self.record()?.pointer("/type/name")?.as_str()
    }
    /// Whether a search wants it: under each word or type the search
    /// names, as the tree places it, and by each maker.
    fn wanted(&self, query: &Query) -> bool {
        let kinds = self.kinds();
        let lineage = self.lineage();
        let kinds = query.kinds.iter().all(|wanted| {
            let lower = wanted.to_lowercase();
            kinds
                .iter()
                .any(|kind| *kind == lower || kind.split('-').any(|word| word == lower))
                || lineage.iter().any(|name| name.eq_ignore_ascii_case(wanted))
                || self.defined.kind.as_str() == lower
        });
        let maker = self.field("manufacturer").unwrap_or("").to_lowercase();
        let makers = (query.makers.iter()).all(|wanted| maker.contains(&wanted.to_lowercase()));
        kinds && makers
    }
    /// The group it is listed in: the functions that made it and its
    /// kind, since one helper may make types of several kinds. None for a
    /// type made by no function of a library.
    fn group(&self) -> Option<(&'a str, &'a [Generic], &'a str)> {
        (!self.defined.made_by.is_empty())
            .then(|| (self.library, self.defined.made_by.as_slice(), self.kind()))
    }
}

/// The coarse SQLite filter uses the same normalization and fields as
/// scoring, including quantities and descriptions on individual ports.
pub(crate) fn search_fields(
    library: &str,
    file: &str,
    defined: &Defined,
) -> (String, String, Option<String>) {
    let entry = Entry {
        library,
        file,
        defined,
    };
    let words = entry
        .searched()
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\0");
    let kinds = entry
        .kinds()
        .into_iter()
        .chain(entry.lineage())
        .chain([defined.kind.as_str()])
        .collect::<Vec<_>>()
        .join("\0")
        .to_lowercase();
    let peers = entry.group().map(|g| json!(g).to_string());
    (words, kinds, peers)
}

/// A part's fields that say what it is rather than how its group's
/// members differ: shown on their own, never as a column.
const IDENTITY: [&str; 8] = [
    "kind",
    "manufacturer",
    "mpn",
    "designation",
    "series",
    "doc",
    "datasheet",
    "type",
];

/// Lower case, with a number and the unit after it written as one word,
/// `24 V` as `24v`, so a search for `24v` finds either.
pub(crate) fn normal(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let chars: Vec<char> = lower.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == ' '
            && i > 0
            && chars[i - 1].is_ascii_digit()
            && chars.get(i + 1).is_some_and(|n| n.is_alphabetic())
        {
            continue;
        }
        out.push(*c);
    }
    out
}

/// The words of a normalised text: runs of letters, digits and dots.
fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|token| token.trim_matches('.'))
        .filter(|token| !token.is_empty())
}

/// A value as a line shows it: text as it is, a quantity with its unit, a
/// list of them joined; none for a record, which only `show` spells out.
fn shown(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "yes" } else { "no" }.to_owned()),
        // A rating in words, `AC-3 9 A 400 V AC`: its category, each
        // quantity, the kind of current it holds on.
        Value::Object(map)
            if map
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.contains("AC") || t.contains("DC")) =>
        {
            let mut words: Vec<String> = map.get("category").and_then(shown).into_iter().collect();
            for (key, value) in map {
                if !["type", "category", "pf"].contains(&key.as_str()) {
                    words.push(shown(value)?);
                }
            }
            words.push(map["type"].as_str()?.to_owned());
            Some(words.join(" "))
        }
        Value::Object(map) => {
            let number = map.get("value")?.as_f64()?;
            let unit = map.get("unit")?.as_str()?;
            Some(format!("{} {}", number_text(number), unit_text(unit)))
        }
        Value::Array(items) => {
            let shown: Option<Vec<String>> = items.iter().map(shown).collect();
            let shown = shown?;
            // Quantities in one unit: a pair of anything but lengths is a
            // rating's range, `0.4 to 0.63 A`, as a library writes one, and
            // more of them its steps, `2, 3, 4 A`; lengths read as a size,
            // `200 × 140 mm`.
            let units: BTreeSet<&str> = (items.iter())
                .filter_map(|item| item.get("unit")?.as_str())
                .collect();
            let values: Vec<f64> = (items.iter())
                .filter_map(|item| item.get("value")?.as_f64())
                .collect();
            if let ([unit], true) = (
                &units.iter().collect::<Vec<_>>()[..],
                items.len() > 1 && values.len() == items.len(),
            ) {
                let values: Vec<String> = values.into_iter().map(number_text).collect();
                let between = match (values.len(), **unit == "mm") {
                    (_, true) => " × ",
                    (2, false) => " to ",
                    _ => ", ",
                };
                return Some(format!("{} {}", values.join(between), unit_text(unit)));
            }
            Some(shown.join(", "))
        }
        Value::Null => None,
    }
}

fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

fn unit_text(unit: &str) -> &str {
    match unit {
        "mm2" => "mm²",
        other => other,
    }
}

/// A text in the order a reader sorts it: each number in it by its size,
/// so `0.10 to 0.16 A` comes before `25 to 32 A` and `S303P-B6` before
/// `S303P-B10`; a number before words.
fn reading(text: &str) -> Vec<(bool, f64, String)> {
    let mut pieces = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let number = rest[..digits].trim_end_matches('.');
        match number.parse::<f64>() {
            Ok(n) if rest.starts_with(|c: char| c.is_ascii_digit()) => {
                pieces.push((false, n, String::new()));
                rest = &rest[number.len()..];
            }
            _ => {
                let words = rest[1..]
                    .find(|c: char| c.is_ascii_digit())
                    .map_or(rest.len(), |at| at + 1);
                pieces.push((true, 0.0, rest[..words].to_owned()));
                rest = &rest[words..];
            }
        }
    }
    pieces
}

/// A rating, `AC(category = "AC-3", current = A(9), ...)`: a record of
/// quantities with the kind of current it holds on.
fn is_rating(value: &Value) -> bool {
    (value.get("type").and_then(Value::as_str)).is_some_and(|t| t == "AC" || t == "DC")
}

/// A part's values by dotted path, `spec.conductors.1.gauge`, each as a
/// line shows it: what a group's types can differ in, however deep
/// their part states it. A rating is walked into, so its current is a
/// value of its own: `utilisation.1.current`.
fn leaves(part: Option<&Map<String, Value>>) -> BTreeMap<String, String> {
    fn walk(path: String, value: &Value, out: &mut BTreeMap<String, String>) {
        let ratings = match value {
            Value::Array(items) => items.iter().any(is_rating),
            other => is_rating(other),
        };
        if !ratings {
            if let Some(shown) = shown(value) {
                out.insert(path, shown);
                return;
            }
        }
        match value {
            Value::Object(map) => {
                for (key, value) in map.iter().filter(|(key, _)| key.as_str() != "pf") {
                    walk(format!("{path}.{key}"), value, out);
                }
            }
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    walk(format!("{path}.{}", i + 1), item, out);
                }
            }
            _ => {}
        }
    }
    let mut out = BTreeMap::new();
    for (key, value) in part.into_iter().flatten() {
        if !IDENTITY.contains(&key.as_str()) {
            walk(key.clone(), value, &mut out);
        }
    }
    out
}

/// What tells `rows` apart: each value whose text is not the same for
/// all of them, those with most values first, a size after a rating, a
/// rating's kind of current last, and a value nearer the top of the part
/// before a deeper one; at most
/// `most`. A value is no column where it says nothing more than one
/// before it: a wire's colour stated on it and on its one conductor, or
/// a rating's power beside its current, which follows from it; nor where
/// fewer than half the rows state it.
fn differing(rows: &[&Entry], most: usize) -> Vec<String> {
    let all: Vec<BTreeMap<String, String>> = rows.iter().map(|m| leaves(m.part())).collect();
    let keys: BTreeSet<&String> = all.iter().flat_map(BTreeMap::keys).collect();
    let is_size = |key: &str| {
        all.iter()
            .filter_map(|values| values.get(key))
            .any(|value| value.ends_with(" mm"))
    };
    let mut varying: Vec<(&String, usize)> = (keys.into_iter())
        .map(|key| {
            let values: BTreeSet<Option<&String>> = all.iter().map(|v| v.get(key)).collect();
            (key, values.len())
        })
        .filter(|(_, count)| *count > 1)
        .filter(|(key, _)| all.iter().filter(|v| v.contains_key(*key)).count() * 2 >= all.len())
        .collect();
    // A rating's kind of current, AC or DC, says least: after every other
    // value, so its voltage beside it is the column.
    varying.sort_by_key(|(key, count)| {
        (
            is_size(key),
            key.ends_with(".type"),
            std::cmp::Reverse(*count),
            key.matches('.').count(),
            key.as_str(),
        )
    });
    let top = |key: &str| key.split('.').next().unwrap_or(key).to_owned();
    // Whether `b`'s value follows from `a`'s in every row.
    let follows = |a: &String, b: &String| {
        let mut seen: BTreeMap<Option<&String>, Option<&String>> = BTreeMap::new();
        all.iter()
            .all(|v| *seen.entry(v.get(a)).or_insert(v.get(b)) == v.get(b))
    };
    let mut chosen: Vec<&String> = vec![];
    for (key, _) in varying {
        if chosen.len() == most {
            break;
        }
        let same = |a: &String| all.iter().all(|v| v.get(a) == v.get(key));
        let within = |a: &String| top(a) == top(key) && follows(a, key);
        if !chosen.iter().any(|before| same(before) || within(before)) {
            chosen.push(key);
        }
    }
    chosen.into_iter().cloned().collect()
}

/// The words every member's doc begins with, cut at the last whole word:
/// what the group is, `Contactor, three poles,`. None when that is no
/// more than a word or two.
fn shared_doc(members: &[&Entry]) -> Option<String> {
    let docs: Vec<String> = (members.iter())
        .map(|m| first_line(m.doc().unwrap_or("")))
        .collect();
    let first = docs.first()?;
    let mut end = first.len();
    for doc in &docs[1..] {
        end = end.min(
            (first.char_indices())
                .zip(doc.chars())
                .find(|((_, a), b)| a != b)
                .map_or(first.len().min(doc.len()), |((i, _), _)| i),
        );
    }
    let mut common = &first[..end];
    if end < first.len() {
        // A word cut short is no word of all of them.
        common = common[..common.rfind(' ').unwrap_or(0)].trim_end();
    }
    let common = common.trim_end_matches([',', ';', ':']).trim_end();
    (common.split_whitespace().count() > 2).then(|| common.to_owned())
}

/// A doc's first paragraph on one line.
fn first_line(doc: &str) -> String {
    (doc.lines().map(str::trim))
        .skip_while(|line| line.is_empty())
        .take_while(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let cut: String = text.chars().take(most).collect();
    let cut = &cut[..cut.rfind(' ').unwrap_or(cut.len())];
    format!("{}…", cut.trim_end_matches([',', ';', ':', ' ']))
}

/// Every type of every library, in the order the libraries list them.
fn entries(libraries: &[Library]) -> Vec<Entry<'_>> {
    (libraries.iter())
        .flat_map(|library| {
            (library.files.iter()).flat_map(move |file| {
                file.defines.iter().map(move |defined| Entry {
                    library: &library.name,
                    file: &file.path,
                    defined,
                })
            })
        })
        .collect()
}

/// What each library has, by kind: per kind the number of types and who
/// makes them, and each file that cannot be read. `pf library` prints it;
/// `pf library find --kind <kind>` lists one kind.
pub fn overview(libraries: &[Library]) -> String {
    let mut text = String::new();
    for library in libraries {
        let types: usize = library.files.iter().map(|f| f.defines.len()).sum();
        text += &format!(
            "{}  {}  {} files, {types} types\n",
            library.name,
            library.root.display(),
            library.files.len()
        );
        for file in &library.files {
            if let Some(error) = &file.error {
                let line = file.line.map(|n| format!(":{n}")).unwrap_or_default();
                text += &format!(
                    "  {}/{}{line}: cannot be read: {error}\n",
                    library.name, file.path
                );
            }
        }
        let mut kinds: BTreeMap<(String, &str), (usize, BTreeSet<&str>)> = BTreeMap::new();
        for entry in entries(std::slice::from_ref(library)) {
            let kind = entry.kind();
            let (count, makers) = kinds.entry((kind.to_lowercase(), kind)).or_default();
            *count += 1;
            makers.extend(entry.field("manufacturer"));
        }
        let width = kinds
            .keys()
            .map(|(_, k)| k.chars().count())
            .max()
            .unwrap_or(0);
        for ((_, kind), (count, makers)) in kinds {
            let makers: Vec<&str> = makers.into_iter().collect();
            let makers = if makers.len() > 5 {
                format!("{} and {} more", makers[..4].join(", "), makers.len() - 4)
            } else {
                makers.join(", ")
            };
            text += format!("  {kind:width$}  {count:3}  {makers}").trim_end();
            text += "\n";
        }
    }
    text
}

/// How many lines `find` aims to print: past it, the largest groups_of are
/// shown by their range alone, and past that the least good are left out.
const LINES: usize = 60;
/// How many groups `find` lists however faintly they hold the words.
const FIRST: usize = 5;
/// How many partial matches `find` lists when no type holds every word.
const PARTIAL: usize = 20;
/// How many values tell a group's types apart on one line.
const COLUMNS: usize = 3;

/// A group of what a search found: one type made by no function, or the
/// types of one group that it found, with all of the group's types.
struct Group<'a> {
    score: u32,
    found: Vec<&'a Entry<'a>>,
    members: Vec<&'a Entry<'a>>,
}

/// The types `query` finds, best first, one line a type, each group's
/// types together under one line that names it; see [`Query`]. A type
/// holds a word when its names, part number, kind, maker, series, the function that made it,
/// values, mating face or doc hold it; a number and its unit are one word
/// (`24v`). When no type holds every word, those that hold most of them,
/// each with the words it lacks.
pub fn find(libraries: &[Library], query: &Query) -> String {
    let words: Vec<String> = query.words.iter().map(|w| normal(w)).collect();
    let all = entries(libraries);
    let wanted: Vec<&Entry> = all.iter().filter(|e| e.wanted(query)).collect();
    let scored: Vec<(&Entry, u32, Vec<&str>)> = (wanted.iter())
        .map(|entry| {
            let (score, lacks) = entry.score(&words);
            (*entry, score, lacks)
        })
        .collect();
    let every: Vec<(&Entry, u32)> = (scored.iter())
        .filter(|(_, _, lacks)| lacks.is_empty())
        .map(|(entry, score, _)| (*entry, *score))
        .collect();
    if every.is_empty() {
        return partial(&scored, &words, query);
    }
    // Each group with all its types, to show its range.
    let mut groups_of: BTreeMap<_, Vec<&Entry>> = BTreeMap::new();
    for entry in &all {
        if let Some(key) = entry.group() {
            groups_of.entry(key).or_default().push(entry);
        }
    }
    let mut groups: Vec<Group> = vec![];
    let mut at: BTreeMap<_, usize> = BTreeMap::new();
    for (entry, score) in every {
        match entry.group() {
            Some(key) => {
                let i = *at.entry(key).or_insert_with(|| {
                    groups.push(Group {
                        score: 0,
                        found: vec![],
                        members: groups_of[&key].clone(),
                    });
                    groups.len() - 1
                });
                groups[i].score = groups[i].score.max(score);
                groups[i].found.push(entry);
            }
            None => groups.push(Group {
                score,
                found: vec![entry],
                members: vec![entry],
            }),
        }
    }
    // Best first; among equals, in the order the libraries list them and
    // each file states them, a group where its function is.
    let libraries_at: BTreeMap<&str, usize> = (libraries.iter().enumerate())
        .map(|(i, l)| (l.name.as_str(), i))
        .collect();
    groups.sort_by_key(|g| {
        let first = g.found[0];
        let line = match first.defined.made_by.last() {
            Some(own) if g.members.len() > 1 => own.line,
            _ => first.defined.line,
        };
        (
            std::cmp::Reverse(g.score),
            libraries_at[first.library],
            first.file,
            line,
        )
    });
    // What holds the words far less closely than the best is counted, not
    // listed, unless all is asked for; the first few are listed however
    // they hold them, so one close match hides nothing.
    let best = groups.first().map_or(0, |g| g.score);
    let mut fainter = 0;
    if !query.all {
        let close = (groups.iter().enumerate())
            .take_while(|(i, g)| *i < FIRST || g.score * 2 >= best)
            .count();
        fainter = groups[close..].iter().map(|g| g.found.len()).sum();
        groups.truncate(close);
    }
    let lines = |g: &Group, open: bool| {
        if g.found.len() == 1 {
            1
        } else if open {
            2 + g.found.len()
        } else {
            2
        }
    };
    let mut open: Vec<bool> = vec![true; groups.len()];
    let total =
        |open: &[bool]| -> usize { groups.iter().zip(open).map(|(g, o)| lines(g, *o)).sum() };
    // Past the budget, the group with most types found is shown by its
    // range, until it fits or every group is.
    while !query.all && total(&open) > LINES {
        let largest = (groups.iter().enumerate())
            .filter(|(i, g)| open[*i] && g.members.len() > 1 && g.found.len() > 3)
            .max_by_key(|(_, g)| g.found.len());
        match largest {
            Some((i, _)) => open[i] = false,
            None => break,
        }
    }
    let mut text = String::new();
    let mut used = 0;
    let mut left = 0;
    for (group, open) in groups.iter().zip(&open) {
        let cost = lines(group, *open);
        if !query.all && used > 0 && used + cost > LINES {
            left += group.found.len();
            continue;
        }
        used += cost;
        text += &if group.found.len() == 1 {
            single(group.found[0]) + "\n"
        } else {
            heading(group, *open)
        };
    }
    let more = |n: usize| format!("{n} more type{}", if n == 1 { "" } else { "s" });
    match (left, fainter) {
        (0, 0) => {}
        (0, fainter) => {
            text += &format!(
                "and {} that hold the words less closely: --all lists them\n",
                more(fainter)
            )
        }
        (left, 0) => {
            text += &format!(
                "and {}: add a word, --kind or --maker to narrow, or --all\n",
                more(left)
            )
        }
        (left, fainter) => {
            text += &format!(
                "and {}, and {fainter} that hold the words less closely: add a word, \
                 --kind or --maker to narrow, or --all\n",
                more(left)
            )
        }
    }
    text
}

/// A type on one line: where it is defined, its name, kind, maker and
/// part number, and the start of its doc.
fn single(entry: &Entry) -> String {
    let made = entry.made();
    let doc = first_line(entry.doc().unwrap_or("(no doc)"));
    [
        entry.at(),
        entry.defined.name.clone(),
        entry.kind().to_owned(),
        made,
        cut(&doc, 110),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("  ")
}

/// A group: one line that names it, the function that made it, where,
/// its kind, maker and series, how many types it has and what they share;
/// then, open, a line of the values that tell them apart and one line a
/// type found, or, closed, the range of those values.
fn heading(group: &Group, open: bool) -> String {
    let first = group.members[0];
    let made_by = &first.defined.made_by;
    let own = made_by.last().expect("a group has a function");
    let at = match own.line {
        Some(line) => format!("{}:{line}", own.file),
        None => own.file.clone(),
    };
    let names: Vec<&str> = made_by.iter().map(|g| g.name.as_str()).collect();
    let shared = |key: &str| {
        let values: BTreeSet<Option<&str>> = group.members.iter().map(|m| m.field(key)).collect();
        match values.into_iter().collect::<Vec<_>>()[..] {
            [Some(one)] => one.to_owned(),
            _ => String::new(),
        }
    };
    let count = if group.found.len() == group.members.len() {
        format!("{} types", group.members.len())
    } else {
        format!("{} of {} types", group.found.len(), group.members.len())
    };
    let mut head = vec![
        at,
        names.join(" > "),
        first.kind().to_owned(),
        [shared("manufacturer"), shared("series")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        count,
    ];
    if let Some(doc) = shared_doc(&group.members) {
        head.push(cut(&doc, 80));
    }
    let mut text = head
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ")
        + "\n";
    // Open, what tells the types listed apart; closed, the range of
    // what tells all of them apart.
    let columns = differing(if open { &group.found } else { &group.members }, COLUMNS);
    let value = |entry: &Entry, key: &str| {
        leaves(entry.part())
            .remove(key)
            .unwrap_or_else(|| "-".to_owned())
    };
    if !open {
        let ranges: Vec<String> = (columns.iter())
            .map(|key| {
                let mut values: Vec<String> =
                    (group.members.iter()).map(|m| value(m, key)).collect();
                values.sort_by(|a, b| {
                    reading(a)
                        .partial_cmp(&reading(b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                values.dedup();
                match &values[..] {
                    [one] => format!("{key} {one}"),
                    [a, b] => format!("{key} {a} | {b}"),
                    [first, .., last] => format!("{key} {first} … {last}"),
                    [] => key.clone(),
                }
            })
            .collect();
        text += &format!("    {}\n", ranges.join("; "));
        return text;
    }
    // In the order of their values, column by column, as a reader
    // sorts them, then by name.
    let mut found = group.found.clone();
    let order = |e: &Entry| -> Vec<Vec<(bool, f64, String)>> {
        (columns.iter())
            .map(|key| reading(&value(e, key)))
            .chain([reading(&e.defined.name)])
            .collect()
    };
    found.sort_by(|a, b| {
        order(a)
            .partial_cmp(&order(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut rows: Vec<Vec<String>> = vec![];
    if !columns.is_empty() {
        rows.push(
            [String::new(), String::new()]
                .into_iter()
                .chain(columns.iter().cloned())
                .collect(),
        );
    }
    for entry in &found {
        let mut row: Vec<String> = [
            entry.defined.name.clone(),
            entry.field("mpn").unwrap_or("").to_owned(),
        ]
        .into_iter()
        .chain(columns.iter().map(|key| value(entry, key)))
        .collect();
        // Members whose values are all the same differ in their docs.
        if columns.is_empty() {
            row.push(cut(&first_line(entry.doc().unwrap_or("")), 80));
        }
        rows.push(row);
    }
    text += &table(&rows, "    ");
    text
}

/// Rows as columns, each as wide as its widest cell.
fn table(rows: &[Vec<String>], indent: &str) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|i| {
            (rows.iter())
                .filter_map(|r| r.get(i))
                .map(|c| c.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut text = String::new();
    for row in rows {
        let mut line = indent.to_owned();
        for (i, cell) in row.iter().enumerate() {
            if i > 0 {
                line += "  ";
            }
            line += cell;
            line += &" ".repeat(widths[i] - cell.chars().count());
        }
        text += line.trim_end();
        text += "\n";
    }
    text
}

/// When no type holds every word: those that hold most, fewest lacking
/// first and best among those, each with the words it lacks.
fn partial(scored: &[(&Entry, u32, Vec<&str>)], words: &[String], query: &Query) -> String {
    let mut some: Vec<&(&Entry, u32, Vec<&str>)> = (scored.iter())
        .filter(|(_, _, lacks)| lacks.len() < words.len())
        .collect();
    if some.is_empty() {
        let among = if query.kinds.is_empty() && query.makers.is_empty() {
            String::new()
        } else {
            " among those asked for".to_owned()
        };
        return format!(
            "no type of the libraries this project loads{among} holds {}\n",
            match words {
                [] => "anything".to_owned(),
                [one] => format!("\"{one}\""),
                _ => format!("any of \"{}\"", words.join("\", \"")),
            }
        );
    }
    some.sort_by_key(|(_, score, lacks)| (lacks.len(), std::cmp::Reverse(*score)));
    let shown = some.len().min(PARTIAL);
    let mut text = format!(
        "no type holds every word; {} of them{}:\n",
        match some.len() {
            1 => "1 holds some".to_owned(),
            n => format!("{n} hold some"),
        },
        if some.len() > shown {
            format!(", the {shown} that hold most")
        } else {
            String::new()
        }
    );
    for (entry, _, lacks) in some.into_iter().take(shown) {
        text += &format!("{}  (lacks {})\n", single(entry), lacks.join(", "));
    }
    text
}

/// One type whole, compact: where it is and how a sheet loads it, the
/// function that made it and its doc; then what a sheet wires, its ports
/// by domain with their parameters, what a call takes, its own nets and
/// circuits and what each terminal takes; then what it states, its
/// part's values, its datasheet and what that does not state; then what a
/// sheet gives it or its library has yet to, its accessories, how it
/// mates and how it is drawn. A value every part has is named once, in
/// `pf library show pf.Part`, not under each type. `name` is its name in its file, its
/// type's name, its part number or its designation; every type it names
/// is shown. Where it names none, what a search for it finds.
pub fn show(libraries: &[Library], name: &str) -> String {
    show_with(libraries, name, &BTreeMap::new())
}

/// A database can supply just the names of siblings rather than loading
/// thousands of unrelated definitions to print "4589 other types".
pub(crate) fn show_with(
    libraries: &[Library],
    name: &str,
    groups: &BTreeMap<String, Vec<String>>,
) -> String {
    let all = entries(libraries);
    let wanted = name.to_lowercase();
    let named: Vec<&Entry> = (all.iter())
        .filter(|entry| {
            [
                Some(entry.defined.name.as_str()),
                entry.defined.id.as_deref(),
                entry.field("mpn"),
                entry.field("designation"),
            ]
            .into_iter()
            .flatten()
            .any(|n| n.to_lowercase() == wanted)
        })
        .collect();
    if named.is_empty() {
        return format!(
            "no type is named {name}; a search for it finds:\n{}",
            find(
                libraries,
                &Query {
                    words: name.split_whitespace().map(str::to_owned).collect(),
                    ..Query::default()
                }
            )
        );
    }
    let mut text = String::new();
    for (i, entry) in named.iter().enumerate() {
        if i > 0 {
            text += "\n";
        }
        text += &whole(entry, &all, groups);
    }
    text
}

fn whole(entry: &Entry, all: &[Entry], groups: &BTreeMap<String, Vec<String>>) -> String {
    let expanded = entry.expanded(all);
    let selected = expanded.as_ref().map(|defined| Entry { defined, ..*entry });
    let entry = selected.as_ref().unwrap_or(entry);
    let defined = entry.defined;
    let record = entry.record();
    // A sheet is made with Module(...); a module a file exports, and every
    // other type, is loaded by its name.
    let sheet = record.and_then(|r| r["sheet"].as_str());
    let usage = match sheet {
        Some(sheet) if defined.line.is_none() => format!("Module(\"{sheet}\")"),
        _ => load_line(entry),
    };
    let mut text = format!("{}  {usage}\n", defined.name);
    // How a sheet uses it, under the line that loads it.
    if let Some(written) = &defined.usage {
        let pad = " ".repeat(defined.name.chars().count() + 2);
        for line in written.lines().filter(|line| *line != usage) {
            text += &format!("{pad}{line}\n");
        }
    }
    let at = entry.at();
    text += &[
        at.clone(),
        // A sheet's id is where it is.
        (defined.id.as_deref())
            .filter(|id| *id != at)
            .unwrap_or_default()
            .to_owned(),
        entry.kind().to_owned(),
        entry.made(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("  ");
    text += "\n";
    if let Some((library, generics, kind)) = entry.group() {
        let own = generics.last().expect("a group has a function");
        let group = (library, generics, kind);
        let siblings: Vec<&str> = match groups.get(&json!(group).to_string()) {
            Some(members) => members
                .iter()
                .map(String::as_str)
                .filter(|n| *n != defined.name)
                .collect(),
            None => all
                .iter()
                .filter(|e| e.group() == Some(group))
                .filter(|e| e.defined.name != defined.name)
                .map(|e| e.defined.name.as_str())
                .collect(),
        };
        let names: Vec<&str> = generics.iter().map(|g| g.name.as_str()).collect();
        text += &format!(
            "made by  {}  {}{}  with {}\n",
            names.join(" > "),
            own.file,
            own.line.map(|l| format!(":{l}")).unwrap_or_default(),
            if siblings.is_empty() {
                "no other type".to_owned()
            } else {
                if siblings.len() > 12 {
                    format!("{} other types", siblings.len())
                } else {
                    siblings.join(", ")
                }
            }
        );
    }
    // Where it is in the tree: the types it is under, and those under it.
    let ty = record.map(|r| &r["type"]).unwrap_or(&Value::Null);
    let lineage: Vec<&str> = (ty["lineage"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if lineage.len() > 1 {
        text += &format!("under  {}\n", lineage[..lineage.len() - 1].join(" > "));
    }
    if let Some(name) = entry.type_name() {
        let children: Vec<String> = (all.iter())
            .filter(|e| e.record().and_then(|r| r.pointer("/type/parent")?.as_str()) == Some(name))
            .map(|e| match e.record().and_then(|r| r.get("maker")) {
                Some(_) => format!("{}(...)", e.defined.name),
                None => e.defined.id.clone().unwrap_or(e.defined.name.clone()),
            })
            .collect();
        if !children.is_empty() {
            text += &format!("under it  {}\n", children.join(", "));
        }
    }
    if let Some(doc) = entry.doc() {
        text += "\n";
        for line in doc.lines() {
            text += line.trim_end();
            text += "\n";
        }
    }
    // A function that makes types: each of its parameters.
    if let Some(maker) = record.and_then(|r| r.get("maker")) {
        let rows: Vec<Vec<String>> = (maker["parameters"].as_array().into_iter().flatten())
            .map(|p| {
                let default = (p["default"].as_str())
                    .map(|d| format!(" = {d}"))
                    .unwrap_or_default();
                vec![
                    format!("{}{default}", p["name"].as_str().unwrap_or_default()),
                    p["doc"].as_str().unwrap_or_default().to_owned(),
                ]
            })
            .collect();
        if !rows.is_empty() {
            text += "\nparameters\n";
            text += &table(&rows, "  ");
        }
    }
    // A module's sheet, where a file exports it, and what the sheet takes.
    if let (Some(sheet), Some(_)) = (sheet, defined.line) {
        text += &format!("\nsheet  {sheet}\n");
    }
    // A test of its library that uses it: a worked example.
    if let Some(example) = &defined.example {
        text += &format!("example  {example}\n");
    }
    if let Some(parameters) = record.and_then(|r| r["parameters"].as_array()) {
        let rows: Vec<Vec<String>> = (parameters.iter())
            .map(|p| {
                let text = |key: &str| p[key].as_str().unwrap_or("").to_owned();
                let when = p["when"]
                    .as_str()
                    .map(|w| format!(" if {w}"))
                    .unwrap_or_default();
                vec![
                    text("name"),
                    format!("{}({}){when}", text("declared"), text("takes")),
                    text("doc"),
                ]
            })
            .collect();
        if !rows.is_empty() {
            text += "\nparameters\n";
            text += &table(&rows, "  ");
        }
    }
    let pins = ports(ty);
    if !pins.is_empty() {
        text += "\n";
        text += &pins;
    }
    // What a call of it takes, exactly: its ports, the values it leaves
    // open and its settings; what every part has is named once.
    if let Some(takes) = record.and_then(|r| r["takes"].as_array()) {
        let mut said = vec![];
        let mut every = false;
        for taken in takes {
            let (Some(key), required) = (taken[0].as_str(), taken[1] == true) else {
                continue;
            };
            if !required && ty["attributes"][key]["declared"] == "pf.Part" {
                every = true;
            } else {
                said.push(format!(
                    "{key}{}",
                    if required { " (required)" } else { "" }
                ));
            }
        }
        if every && entry.type_name() != Some("pf.Part") {
            said.push("what every part has (pf library show pf.Part)".to_owned());
        }
        if !said.is_empty() {
            text += &format!("takes  {}\n", said.join(", "));
        }
    }
    if let Some(nets) = ty["nets"].as_array() {
        let joined: Vec<String> = (nets.iter())
            .map(|net| {
                let ports = net.get("ports").unwrap_or(net);
                let ports: Vec<&str> = (ports.as_array().into_iter().flatten())
                    .filter_map(Value::as_str)
                    .collect();
                ports.join(" = ")
            })
            .collect();
        text += &format!("nets  {}\n", joined.join("; "));
    }
    if let Some(circuits) = ty["circuits"].as_object() {
        text += "circuits\n";
        let rows: Vec<Vec<String>> = (circuits.iter())
            .map(|(name, circuit)| {
                let fields: Vec<String> = (circuit["fields"].as_array().into_iter().flatten())
                    .filter_map(|f| Some(format!("{} {}", f[0].as_str()?, f[1].as_str()?)))
                    .collect();
                vec![
                    name.clone(),
                    circuit["interface"].as_str().unwrap_or("").to_owned(),
                    fields.join(", "),
                    circuit["doc"].as_str().unwrap_or("").to_owned(),
                ]
            })
            .collect();
        text += &table(&rows, "  ");
    }
    text += &landings(ty);
    // The part's values, each on its line.
    if let Some(part) = entry.part() {
        let mut rows: Vec<Vec<String>> = vec![];
        for (key, value) in part {
            if !["kind", "kinds", "doc", "datasheet", "type"].contains(&key.as_str()) {
                spread(key, value, &mut rows);
            }
        }
        if !rows.is_empty() {
            text += "\npart\n";
            text += &table(&rows, "  ");
        }
    }
    let datasheet = (ty["datasheet"].as_str())
        .or_else(|| entry.field("datasheet"))
        .map(str::to_owned);
    if let Some(link) = datasheet {
        text += &format!(
            "\ndatasheet  {link}{}\n",
            (ty["sourced"]["read"].as_str())
                .map(|day| format!("  read {day}"))
                .unwrap_or_default()
        );
    }
    if let Some(unread) = ty["sourced"]["unread"].as_object() {
        text += "unread\n";
        let rows: Vec<Vec<String>> = (unread.iter())
            .map(|(value, why)| vec![value.clone(), why.as_str().unwrap_or("").to_owned()])
            .collect();
        text += &table(&rows, "  ");
    }
    // What a sheet gives it or its library has yet to: each value its
    // own types declare, those every part has named once
    // (`pf library show pf.Part`). A value the part states is under
    // `part`, one its source does not under `unread`.
    let own = |attribute: &Value| {
        attribute["declared"].as_str() != Some("pf.Part") || entry.type_name() == Some("pf.Part")
    };
    let orderable = entry.field("mpn").is_some();
    let (mut gaps, mut open, mut unstated, mut settings) = (vec![], vec![], vec![], vec![]);
    for (name, attribute) in
        (ty["attributes"].as_object().into_iter().flatten()).filter(|(_, attribute)| own(attribute))
    {
        let mut how = vec![attribute["type"].as_str().unwrap_or("").to_owned()];
        if attribute["required"] == true {
            how.push("required".to_owned());
        }
        if let Some(declared) = attribute["declared"].as_str() {
            if Some(declared) != entry.type_name() {
                how.push(format!("from {declared}"));
            }
        }
        if let Some(default) = shown(&attribute["default"]) {
            how.push(format!("default {default}"));
        }
        if let Some(allowed) = attribute["allowed"].as_array() {
            let allowed: Vec<String> = allowed.iter().filter_map(shown).collect();
            how.push(format!("one of {}", allowed.join(", ")));
        }
        let row = vec![
            name.clone(),
            how.join(", "),
            attribute["doc"].as_str().unwrap_or("").to_owned(),
        ];
        if attribute["sort"] == "setting" {
            settings.push(row);
            continue;
        }
        match state(entry, name, attribute) {
            "gap" => gaps.push(row),
            "open" if orderable => unstated.push(name.as_str()),
            "open" => open.push(row),
            _ => {}
        }
    }
    // A type ordered as it is leaves a required value open: its library's
    // gap, which no sheet fills.
    for (heading, rows) in [("gaps", &gaps), ("values", &open), ("settings", &settings)] {
        if !rows.is_empty() {
            text += &format!("{heading}\n{}", table(rows, "  "));
        }
    }
    if !unstated.is_empty() {
        text += &format!("not stated  {}\n", unstated.join(", "));
    }
    if let Some(accessories) = ty["accessories"].as_object() {
        text += "accessories\n";
        let rows: Vec<Vec<String>> = (accessories.iter())
            .map(|(role, part)| {
                let made = [&part["manufacturer"], &part["mpn"], &part["designation"]]
                    .into_iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ");
                vec![role.clone(), made]
            })
            .collect();
        text += &table(&rows, "  ");
    }
    let aspects = record.map(|r| &r["aspects"]).unwrap_or(&Value::Null);
    let mut faces = vec![];
    if aspects["mating"].is_object() {
        faces.push(&aspects["mating"]);
        faces.extend(aspects["mating"]["faces"].as_array().into_iter().flatten());
    }
    for face in faces.into_iter().filter(|f| f["arrangement"].is_string()) {
        let words: Vec<&str> = ["arrangement", "gender", "role"]
            .into_iter()
            .filter_map(|key| face[key].as_str())
            .collect();
        let mates: Vec<&str> = (face["mates_with"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect();
        text += &format!(
            "mates  {}{}\n",
            words.join(" "),
            if mates.is_empty() {
                String::new()
            } else {
                format!(", with {}", mates.join(", "))
            }
        );
    }
    let mut drawn = vec![];
    if let Some(symbols) = aspects["presentation"]["symbol"].as_object() {
        let names: Vec<&str> = symbols
            .values()
            .filter_map(|s| s["name"].as_str())
            .collect();
        if !names.is_empty() {
            drawn.push(format!("symbol {}", names.join(", ")));
        }
    }
    if let Some(views) = aspects["presentation"]["representations"].as_array() {
        let names: Vec<&str> = views.iter().filter_map(Value::as_str).collect();
        if !names.is_empty() {
            drawn.push(format!("views {}", names.join(", ")));
        }
    }
    if let Some(mount) = aspects["mount"].as_object() {
        drawn.push(match (mount.get("on"), mount.get("line").and_then(shown)) {
            (Some(on), Some(line)) => format!("on {} at {line}", on.as_str().unwrap_or("")),
            (Some(on), None) => format!("on {}", on.as_str().unwrap_or("")),
            _ => "mounted".to_owned(),
        });
    }
    if let Some(file) = aspects["solid"]["file"].as_str() {
        drawn.push(format!("solid {file}"));
    }
    if let Some(file) = aspects["footprint"]["file"].as_str() {
        drawn.push(format!("footprint {file}"));
    }
    if !drawn.is_empty() {
        text += &format!("drawn  {}\n", drawn.join("; "));
    }
    text
}

/// A value as rows of `key value`: on one row where it fits, else a
/// record a row per field and a list a row per item, by dotted keys, as
/// `spec.conductors.1`. What states nothing, an empty text or record, is
/// left out.
fn spread(key: &str, value: &Value, rows: &mut Vec<Vec<String>>) {
    let line = compact(value);
    if line.is_empty() || line == "{}" || line == "[]" {
        return;
    }
    if line.chars().count() <= 80 || shown(value).is_some() {
        rows.push(vec![key.to_owned(), line]);
        return;
    }
    match value {
        Value::Object(map) => {
            for (field, value) in map.iter().filter(|(field, _)| field.as_str() != "pf") {
                spread(&format!("{key}.{field}"), value, rows);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                spread(&format!("{key}.{}", i + 1), item, rows);
            }
        }
        _ => rows.push(vec![key.to_owned(), line]),
    }
}

/// A value on one line: a quantity with its unit, a record as its keys
/// and values.
fn compact(value: &Value) -> String {
    if let Some(shown) = shown(value) {
        return shown;
    }
    match value {
        Value::Object(map) => {
            let parts: Vec<String> = (map.iter())
                .filter(|(key, _)| key.as_str() != "pf")
                .map(|(key, value)| format!("{key} {}", compact(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        Value::Array(items) => {
            format!(
                "[{}]",
                items.iter().map(compact).collect::<Vec<_>>().join(", ")
            )
        }
        _ => String::new(),
    }
}

/// A type's ports in the order it declares them, under its domain's word
/// for them: each with the parameter a sheet passes it by, its marking,
/// whether it may be left open, a jack's face and speed, and its doc.
fn ports(ty: &Value) -> String {
    let Some(ports) = ty["ports"].as_object() else {
        return String::new();
    };
    let order: Vec<&str> = match ty["port_order"].as_array() {
        Some(order) => order.iter().filter_map(Value::as_str).collect(),
        None => ports.keys().map(String::as_str).collect(),
    };
    let mut by_domain: Vec<(String, Vec<Vec<String>>)> = vec![];
    for marking in order {
        let port = &ports[marking];
        let domain = port["domain"].as_str().unwrap_or("electrical");
        let heading = format!("{}s", pf_aspects::words(domain).port);
        let jack = [
            port.pointer("/jack/face/name").and_then(Value::as_str),
            port.pointer("/jack/speed/name").and_then(Value::as_str),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        // A marking that is a name is its own parameter, and the record
        // leaves it out.
        let named = marking
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
            && marking.chars().all(|c| c.is_alphanumeric() || c == '_');
        let parameter = (port["parameter"].as_str()).unwrap_or(if named { marking } else { "" });
        let row = vec![
            parameter.to_owned(),
            marking.to_owned(),
            if port["optional"] == true {
                "open".to_owned()
            } else {
                String::new()
            },
            jack,
            port["doc"].as_str().unwrap_or("").to_owned(),
        ];
        match by_domain.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, rows)) => rows.push(row),
            None => by_domain.push((heading, vec![row])),
        }
    }
    let mut text = String::new();
    for (heading, rows) in by_domain {
        // A column no port fills is left out.
        let filled: Vec<usize> = (0..rows[0].len())
            .filter(|i| rows.iter().any(|r| !r[*i].is_empty()))
            .collect();
        let rows: Vec<Vec<String>> = (rows.iter())
            .map(|r| filled.iter().map(|i| r[*i].clone()).collect())
            .collect();
        text += &format!("{heading} ({})\n", rows.len());
        text += &table(&rows, "  ");
    }
    text
}

/// What each terminal takes, ports that take the same on one line: each
/// form's stranding, what is on its end and its sizes, the strip length,
/// how many conductors.
fn landings(ty: &Value) -> String {
    let Some(landing) = ty["landing"].as_object() else {
        return String::new();
    };
    let order: Vec<&str> = match ty["port_order"].as_array() {
        Some(order) => order.iter().filter_map(Value::as_str).collect(),
        None => landing.keys().map(String::as_str).collect(),
    };
    let mut lines: Vec<(Vec<&str>, String)> = vec![];
    let keys: Vec<&str> = (order.iter().copied())
        .filter(|port| landing.contains_key(*port))
        .chain(
            landing
                .keys()
                .map(String::as_str)
                .filter(|k| !order.contains(k)),
        )
        .collect();
    for port in keys {
        let land = &landing[port];
        let mut said: Vec<String> = (land["forms"].as_array().into_iter().flatten())
            .map(|form| {
                [
                    // Two conductors of one size in the clamp, as a
                    // maker's `2x` states them.
                    (form["conductors"].as_u64())
                        .filter(|n| *n > 1)
                        .map(|n| format!("{n} ×")),
                    form["stranding"].as_str().map(str::to_owned),
                    form["termination"].as_str().map(str::to_owned),
                    gauges(&form["gauge"]),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
            })
            .collect();
        if said.is_empty() {
            said.extend(gauges(&land["gauge"]));
        }
        if let Some(strip) = gauges(&json!([{"range": land["strip"]}])) {
            said.push(format!("strip {strip}"));
        }
        let per_form =
            (land["forms"].as_array().into_iter().flatten()).any(|f| f["conductors"].is_u64());
        if let Some(n) = land["conductors"].as_u64().filter(|n| *n > 1 && !per_form) {
            said.push(format!("{n} conductors"));
        }
        // A landing that states no size says nothing a reader can use here.
        if said.is_empty() {
            continue;
        }
        let line = said.join("; ");
        match lines.iter_mut().find(|(_, l)| *l == line) {
            Some((ports, _)) => ports.push(port),
            None => lines.push((vec![port], line)),
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    let rows: Vec<Vec<String>> = (lines.into_iter())
        .map(|(ports, line)| vec![ports.join(" "), line])
        .collect();
    format!("landing\n{}", table(&rows, "  "))
}

/// Conductor sizes, `0.75 to 2.5 mm²`, or each size.
fn gauges(gauge: &Value) -> Option<String> {
    let sizes: Vec<String> = (gauge.as_array().into_iter().flatten())
        .filter_map(|g| {
            if let Some([a, b]) = g["range"].as_array().map(Vec::as_slice) {
                let (a, b) = (shown(a)?, shown(b)?);
                if a == b {
                    return Some(a);
                }
                let unit = b.rsplit(' ').next().unwrap_or("");
                Some(format!(
                    "{} to {b}",
                    a.strip_suffix(&format!(" {unit}")).unwrap_or(&a)
                ))
            } else {
                shown(&g["size"])
            }
        })
        .collect();
    (!sizes.is_empty()).then(|| sizes.join(", "))
}

/// What a type says of a value of its part: `fixed`, it states it;
/// `unread`, its source does not; `gap`, a part that is ordered leaves
/// open what a type it is under requires; else `open`, an instance's.
fn state(entry: &Entry, name: &str, attribute: &Value) -> &'static str {
    let unread = entry
        .record()
        .and_then(|r| r.pointer("/type/sourced/unread")?.as_object());
    if entry.part().is_some_and(|part| part.contains_key(name)) {
        "fixed"
    } else if unread.is_some_and(|u| u.contains_key(name)) {
        "unread"
    } else if entry.field("mpn").is_some() && attribute["required"] == true {
        "gap"
    } else {
        "open"
    }
}

/// How a sheet loads a type: a sheet by `Module(...)`, anything else by
/// its name from its file.
fn load_line(entry: &Entry) -> String {
    match (
        entry.record().and_then(|r| r["sheet"].as_str()),
        entry.defined.line,
    ) {
        (Some(sheet), None) => format!("Module(\"{sheet}\")"),
        _ => format!(
            "load(\"{}/{}\", \"{}\")",
            entry.library,
            entry.file,
            entry
                .record()
                .and_then(|r| r["variant"]["factory"].as_str())
                .unwrap_or(&entry.defined.name)
        ),
    }
}

/// One type as a row: what `find --json` lists, and `library_find` gives
/// an agent.
fn row(entry: &Entry) -> Value {
    json!({
        "name": entry.defined.name,
        "load": load_line(entry),
        "type": entry.type_name().or(entry.defined.id.as_deref()),
        "path": entry.lineage(),
        "kind": entry.kind(),
        "maker": entry.field("manufacturer"),
        "mpn": entry.field("mpn"),
        "usage": entry.defined.usage,
        "source": entry.at(),
        "doc": entry.doc().map(first_line),
    })
}

/// The types `query` finds, as [`find`] lists them, best first, one row a
/// type: those that hold every word; where none does, those that hold
/// most, each with the words it `lacks`.
pub fn find_json(libraries: &[Library], query: &Query) -> Value {
    let words: Vec<String> = query.words.iter().map(|w| normal(w)).collect();
    let all = entries(libraries);
    let libraries_at: BTreeMap<&str, usize> = (libraries.iter().enumerate())
        .map(|(i, l)| (l.name.as_str(), i))
        .collect();
    let mut scored: Vec<(&Entry, u32, Vec<&str>)> = (all.iter())
        .filter(|e| e.wanted(query))
        .map(|entry| {
            let (score, lacks) = entry.score(&words);
            (entry, score, lacks)
        })
        .collect();
    let every = scored.iter().any(|(_, _, lacks)| lacks.is_empty());
    if every {
        scored.retain(|(_, _, lacks)| lacks.is_empty());
        scored.sort_by_key(|(e, score, _)| {
            (
                std::cmp::Reverse(*score),
                libraries_at[e.library],
                e.file,
                e.defined.line,
            )
        });
        // What holds the words far less closely than the best is left out,
        // unless all is asked for.
        let best = scored.first().map_or(0, |(_, score, _)| *score);
        if !query.all {
            let close = (scored.iter().enumerate())
                .take_while(|(i, (_, score, _))| *i < FIRST || score * 2 >= best)
                .count();
            scored.truncate(close);
        }
    } else {
        scored.retain(|(_, _, lacks)| lacks.len() < words.len());
        scored.sort_by_key(|(_, score, lacks)| (lacks.len(), std::cmp::Reverse(*score)));
        scored.truncate(PARTIAL);
    }
    let mut omitted = 0;
    if !query.all {
        let mut families = BTreeMap::new();
        scored.retain(|(e, _, _)| {
            let Some(factory) = e.record().and_then(|r| r["variant"]["factory"].as_str()) else {
                return true;
            };
            let n = families.entry((e.library, e.file, factory)).or_insert(0);
            *n += 1;
            if *n > 20 {
                omitted += 1;
                false
            } else {
                true
            }
        });
    }
    let rows: Vec<Value> = (scored.iter())
        .map(|(entry, _, lacks)| {
            let mut row = row(entry);
            if !lacks.is_empty() {
                row["lacks"] = json!(lacks);
            }
            row
        })
        .collect();
    let mut result = json!({"every_word": every, "rows": rows});
    if omitted > 0 {
        result["omitted_variants"] = omitted.into();
    }
    result
}

/// Each type `name` names, whole, as [`show`] prints it: where it stands
/// and what is under it, its usage, its ports, what a call takes, its
/// part's values, each attribute and setting with what the type says of
/// it, its datasheet and where it is defined. Where `name` names none,
/// what a search for it finds.
pub fn show_json(libraries: &[Library], name: &str) -> Value {
    let all = entries(libraries);
    let wanted = name.to_lowercase();
    let named: Vec<&Entry> = (all.iter())
        .filter(|entry| {
            [
                Some(entry.defined.name.as_str()),
                entry.defined.id.as_deref(),
                entry.field("mpn"),
                entry.field("designation"),
            ]
            .into_iter()
            .flatten()
            .any(|n| n.to_lowercase() == wanted)
        })
        .collect();
    if named.is_empty() {
        let query = Query {
            words: name.split_whitespace().map(str::to_owned).collect(),
            ..Query::default()
        };
        return json!({"types": [], "search": find_json(libraries, &query)});
    }
    let types: Vec<Value> = named.iter().map(|entry| whole_json(entry, &all)).collect();
    json!({"types": types})
}

fn whole_json(entry: &Entry, all: &[Entry]) -> Value {
    let expanded = entry.expanded(all);
    let selected = expanded.as_ref().map(|defined| Entry { defined, ..*entry });
    let entry = selected.as_ref().unwrap_or(entry);
    let record = entry.record();
    let ty = record.map(|r| &r["type"]).unwrap_or(&Value::Null);
    let mut out = row(entry);
    out["doc"] = json!(entry.doc());
    out["parent"] = ty["parent"].clone();
    out["under_it"] = json!(entry.type_name().map(|name| {
        (all.iter())
            .filter(|e| e.record().and_then(|r| r.pointer("/type/parent")?.as_str()) == Some(name))
            .map(|e| e.defined.id.clone().unwrap_or(e.defined.name.clone()))
            .collect::<Vec<_>>()
    }));
    out["made_by"] = json!(entry.defined.made_by);
    out["example"] = json!(entry.defined.example);
    out["part"] = json!(entry.part());
    out["datasheet"] = json!({
        "link": ty["datasheet"].as_str().or_else(|| entry.field("datasheet")),
        "read": ty["sourced"]["read"],
        "unread": ty["sourced"]["unread"],
    });
    let order: Vec<&str> = match ty["port_order"].as_array() {
        Some(order) => order.iter().filter_map(Value::as_str).collect(),
        None => (ty["ports"].as_object().into_iter().flatten())
            .map(|(k, _)| k.as_str())
            .collect(),
    };
    out["ports"] = json!(order
        .iter()
        .map(|marking| {
            let port = &ty["ports"][*marking];
            json!({
                "marking": marking,
                "parameter": port["parameter"].as_str().unwrap_or(marking),
                "domain": port["domain"],
                "optional": port["optional"] == true,
                "doc": port["doc"],
            })
        })
        .collect::<Vec<_>>());
    out["circuits"] = ty["circuits"].clone();
    out["takes"] = record.map_or(Value::Null, |r| r["takes"].clone());
    let table = |sort: &str| -> Vec<Value> {
        (ty["attributes"].as_object().into_iter().flatten())
            .filter(|(_, a)| a["sort"].as_str().unwrap_or("value") == sort)
            .map(|(name, attribute)| {
                let mut said = json!({
                    "name": name,
                    "type": attribute["type"],
                    "required": attribute["required"] == true,
                    "declared": attribute["declared"],
                    "default": attribute["default"],
                    "allowed": attribute["allowed"],
                    "doc": attribute["doc"],
                });
                if sort == "value" {
                    said["state"] = json!(state(entry, name, attribute));
                    said["value"] = entry
                        .part()
                        .and_then(|p| p.get(name))
                        .cloned()
                        .unwrap_or(Value::Null);
                }
                said
            })
            .collect()
    };
    out["attributes"] = json!(table("value"));
    out["settings"] = json!(table("setting"));
    if let Some(maker) = record.and_then(|r| r.get("maker")) {
        out["parameters"] = maker["parameters"].clone();
    }
    if let Some(parameters) = record.and_then(|r| r.get("parameters")) {
        out["parameters"] = parameters.clone();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_eval::catalogue::{File, Kind};

    fn part(name: &str, line: u32, made_by: &[&str], part: Value) -> Defined {
        Defined {
            name: name.to_owned(),
            kind: Kind::Component,
            doc: None,
            line: Some(line),
            id: None,
            record: Some(json!({"aspects": {"part": part}, "type": {}})),
            usage: None,
            example: None,
            made_by: (made_by.iter())
                .map(|name| Generic {
                    name: (*name).to_owned(),
                    file: "@parts/wires.star".to_owned(),
                    line: Some(1),
                })
                .collect(),
        }
    }

    fn library(defines: Vec<Defined>) -> Vec<Library> {
        vec![Library {
            name: "@parts".to_owned(),
            root: "/parts".into(),
            files: vec![File {
                path: "wires.star".to_owned(),
                defines,
                error: None,
                line: None,
                choices: vec![],
                names: vec![],
            }],
        }]
    }

    fn query(words: &[&str]) -> Query {
        Query {
            words: words.iter().map(|w| (*w).to_owned()).collect(),
            ..Query::default()
        }
    }

    #[test]
    fn a_group_too_long_to_list_is_shown_by_its_range() {
        // Seventy sizes of one wire, made by one helper: listed whole they
        // pass the budget, so the group is one line and its range.
        let wires: Vec<Defined> = (1..=70)
            .map(|n| {
                part(
                    &format!("W{n}"),
                    n + 10,
                    &["_wire"],
                    json!({"kind": "wire", "manufacturer": "Acme", "mpn": format!("W-{n}"),
                           "gauge": {"value": n as f64 / 10.0, "unit": "mm2"}, "colour": "BK"}),
                )
            })
            .collect();
        let text = find(&library(wires.clone()), &query(&["wire"]));
        assert_eq!(
            text,
            "@parts/wires.star:1  _wire  wire  Acme  70 types\n    gauge 0.1 mm² … 7 mm²\n"
        );
        // Asked for all, each is listed.
        let all = find(
            &library(wires),
            &Query {
                all: true,
                ..query(&["wire"])
            },
        );
        assert_eq!(all.lines().count(), 72, "{all}");
        assert!(
            all.lines().nth(2).unwrap().starts_with("    W1   W-1"),
            "{all}"
        );
    }

    #[test]
    fn what_holds_the_words_far_less_closely_is_counted_past_the_first_few() {
        // Eight wires by their kind, and one cable whose doc mentions wire.
        let mut defines: Vec<Defined> = (1..=8)
            .map(|n| {
                part(
                    &format!("W{n}"),
                    n,
                    &[],
                    json!({"kind": "wire", "mpn": format!("W-{n}")}),
                )
            })
            .collect();
        let mut cable = part("C", 20, &[], json!({"kind": "cable", "mpn": "C-1"}));
        cable.record.as_mut().unwrap()["type"]["doc"] = json!("Four wires in a jacket.");
        defines.push(cable);
        let text = find(&library(defines), &query(&["wire"]));
        assert_eq!(text.lines().count(), 9, "{text}");
        assert!(!text.contains("  C  "), "{text}");
        assert!(
            text.ends_with("and 1 more type that hold the words less closely: --all lists them\n"),
            "{text}"
        );
    }

    #[test]
    fn a_group_differs_in_values_however_deep_and_else_in_its_docs() {
        // A wire's colour stated on it and on its one conductor is one
        // column; its gauge, only in its spec, is another.
        let wire = |name: &str, colour: &str, gauge: f64| {
            part(
                name,
                1,
                &["_wire"],
                json!({"kind": "wire", "mpn": name, "colour": colour, "spec": {"conductors":
                    {"1": {"colour": colour, "gauge": {"value": gauge, "unit": "mm2"}}}}}),
            )
        };
        let text = find(
            &library(vec![wire("A", "BK", 1.0), wire("B", "RD", 0.5)]),
            &query(&["wire"]),
        );
        assert_eq!(
            text,
            "@parts/wires.star:1  _wire  wire  2 types\n          \
             colour  spec.conductors.1.gauge\n    \
             A  A  BK      1 mm²\n    \
             B  B  RD      0.5 mm²\n"
        );
        // Terminals whose parts state the same values differ in their docs.
        let terminal = |name: &str, doc: &str| {
            let mut t = part(
                name,
                1,
                &["_terminal"],
                json!({"kind": "terminal", "mpn": name}),
            );
            t.record.as_mut().unwrap()["type"]["doc"] = json!(doc);
            t
        };
        let text = find(
            &library(vec![
                terminal("EL1", "8-channel digital input."),
                terminal("EL2", "4-channel digital input."),
            ]),
            &query(&["terminal"]),
        );
        assert!(
            text.contains("    EL1  EL1  8-channel digital input.\n"),
            "{text}"
        );
    }

    #[test]
    fn a_series_is_told_apart_by_the_values_inside_its_ratings_in_their_order() {
        // Contactors of three sizes, each with three coils: the coil's
        // voltage and the AC-3 current tell them apart, the power beside
        // the current says nothing more, and a value only one of the
        // types states is no column where it tells none apart.
        let contactor = |size: u32, coil: &str| {
            let voltage = match coil {
                "Z" => json!({"value": 24, "unit": "V"}),
                "11" => json!([{"value": 24, "unit": "V"}, {"value": 60, "unit": "V"}]),
                _ => json!([{"value": 100, "unit": "V"}, {"value": 250, "unit": "V"}]),
            };
            let power = [(9, 4.0), (12, 5.5), (18, 7.5)]
                .iter()
                .find(|(s, _)| *s == size)
                .unwrap()
                .1;
            let mut values = json!({"kind": "contactor", "mpn": format!("AF{size}-{coil}"),
                "coil": [{"type": if coil == "Z" { "DC" } else { "AC" }, "voltage": voltage}],
                "utilisation": [{"type": "AC", "category": "AC-3", "current": {"value": size, "unit": "A"},
                                 "power": {"value": power, "unit": "kW"}, "voltage": {"value": 400, "unit": "V"}}]});
            if size == 9 && coil == "Z" {
                values["coil_holding"] =
                    json!([{"type": "DC", "power": {"value": 2, "unit": "W"}}]);
            }
            part(&format!("AF{size}_{coil}"), 1, &["_af"], values)
        };
        let all: Vec<Defined> = [18, 9, 12]
            .into_iter()
            .flat_map(|size| {
                [
                    contactor(size, "13"),
                    contactor(size, "Z"),
                    contactor(size, "11"),
                ]
            })
            .collect();
        let text = find(&library(all), &query(&["contactor"]));
        assert_eq!(
            text,
            "@parts/wires.star:1  _af  contactor  9 types\n                      \
             coil.1.voltage  utilisation.1.current\n    \
             AF9_Z    AF9-Z    24 V            9 A\n    \
             AF12_Z   AF12-Z   24 V            12 A\n    \
             AF18_Z   AF18-Z   24 V            18 A\n    \
             AF9_11   AF9-11   24 to 60 V      9 A\n    \
             AF12_11  AF12-11  24 to 60 V      12 A\n    \
             AF18_11  AF18-11  24 to 60 V      18 A\n    \
             AF9_13   AF9-13   100 to 250 V    9 A\n    \
             AF12_13  AF12-13  100 to 250 V    12 A\n    \
             AF18_13  AF18-13  100 to 250 V    18 A\n"
        );
    }

    #[test]
    fn a_type_shows_what_a_sheet_wires_before_what_it_states_and_names_what_every_part_has_once() {
        let mut relay = part(
            "R24",
            3,
            &[],
            json!({"kind": "relay", "manufacturer": "Acme", "mpn": "R-24", "coil": "24 V DC"}),
        );
        let attribute = |declared: &str, required: bool, doc: &str| json!({"type": "string", "declared": declared, "required": required, "doc": doc});
        relay.record.as_mut().unwrap()["type"] = json!({
            "name": "acme.R24",
            "ports": {"A1": {"doc": "coil +"}, "A2": {"doc": "coil -"}},
            "landing": {"A1": {"forms": [{"stranding": "solid", "termination": "bare",
                "gauge": [{"range": [{"value": 0.5, "unit": "mm2"}, {"value": 2.5, "unit": "mm2"}]}]},
                {"stranding": "solid", "termination": "bare", "conductors": 2,
                "gauge": [{"range": [{"value": 0.5, "unit": "mm2"}, {"value": 1.5, "unit": "mm2"}]}]}]}},
            "attributes": {
                "colour": attribute("pf.Part", false, "its colour"),
                "coil": attribute("pf.Relay", true, "what its coil is driven with"),
                "contacts": attribute("pf.Relay", true, "its contacts"),
                "lifetime": attribute("pf.Relay", false, "how many switchings it lasts"),
            },
        });
        let text = show(&library(vec![relay]), "R24");
        let at = |heading: &str| {
            text.find(heading)
                .unwrap_or_else(|| panic!("{heading} in\n{text}"))
        };
        assert!(at("\npins (2)\n") < at("\nlanding\n"), "{text}");
        assert!(at("\nlanding\n") < at("\npart\n"), "{text}");
        assert!(at("\npart\n") < at("\ngaps\n"), "{text}");
        // Two conductors in the clamp are said with their own sizes.
        assert!(
            text.contains("A1  solid bare 0.5 to 2.5 mm²; 2 × solid bare 0.5 to 1.5 mm²\n"),
            "{text}"
        );
        // What the part states is under `part` alone; what it is required
        // to state and does not is a gap; what it may, a name; what every
        // part has, nothing.
        assert!(
            text.contains("gaps\n  contacts  string, required, from pf.Relay  its contacts\n"),
            "{text}"
        );
        assert!(text.contains("not stated  lifetime\n"), "{text}");
        assert!(!text.contains("colour"), "{text}");
        assert_eq!(text.matches("\n  coil ").count(), 1, "{text}");
    }

    #[test]
    fn values_are_read_as_a_reader_reads_them() {
        assert_eq!(normal("Coil 24 V DC, 0.5 A"), "coil 24v dc, 0.5a");
        assert_eq!(
            tokens("power-supply 24v").collect::<Vec<_>>(),
            ["power", "supply", "24v"]
        );
        fn sorted<'a>(texts: &[&'a str]) -> Vec<&'a str> {
            let mut texts = texts.to_vec();
            texts.sort_by(|a, b| reading(a).partial_cmp(&reading(b)).unwrap());
            texts
        }
        assert_eq!(
            sorted(&["25 to 32 A", "0.10 to 0.16 A", "none", "2.5 A"]),
            ["0.10 to 0.16 A", "2.5 A", "25 to 32 A", "none"]
        );
        assert_eq!(
            sorted(&["S303P-B10", "S303P-B6", "S303P-C6"]),
            ["S303P-B6", "S303P-B10", "S303P-C6"]
        );
        assert_eq!(
            sorted(&["24 to 60 V", "100 to 250 V", "24 V"]),
            ["24 V", "24 to 60 V", "100 to 250 V"]
        );
        assert_eq!(
            shown(&json!([{"value": 200, "unit": "mm"}, {"value": 150.5, "unit": "mm"}])).unwrap(),
            "200 × 150.5 mm"
        );
        assert_eq!(
            shown(&json!({"value": 1.5, "unit": "mm2"})).unwrap(),
            "1.5 mm²"
        );
        assert_eq!(
            shown(&json!([{"value": 0.4, "unit": "A"}, {"value": 0.63, "unit": "A"}])).unwrap(),
            "0.4 to 0.63 A"
        );
        assert_eq!(
            shown(&json!([{"value": 0.5, "unit": "mm2"}, {"value": 2.5, "unit": "mm2"}])).unwrap(),
            "0.5 to 2.5 mm²"
        );
        assert_eq!(
            shown(&json!([{"value": 2, "unit": "A"}, {"value": 3, "unit": "A"}, {"value": 10, "unit": "A"}])).unwrap(),
            "2, 3, 10 A"
        );
        assert_eq!(
            shown(&json!([{"value": 45, "unit": "mm"}, {"value": 90, "unit": "mm"}, {"value": 78.5, "unit": "mm"}]))
                .unwrap(),
            "45 × 90 × 78.5 mm"
        );
    }
}
