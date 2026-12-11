//! How a sheet uses a library's type, written from the type as it
//! evaluated, never by hand: its `load(...)` line and one call that passes
//! exactly what the type requires, each with a value that evaluates. A port
//! a part needs is given a net of its domain, `Net("l1")`; a circuit, an
//! instance of its interface; an open value or a setting it requires, a
//! quantity of its unit. Optional ports and values with a default are left
//! out: the call is the least a sheet writes. A wire or a cord is the line
//! a layout sheet writes, between the ports `a.p` and `b.p` (a cord's, the
//! jacks its plugs mate), which `ends` places for the check. `pf library
//! check` evaluates every one.
use std::collections::BTreeMap;

use serde_json::Value;

use crate::catalogue::{Defined, Kind};
use crate::units;

/// Where a name a usage calls is loaded from, by name: the interfaces a
/// library defines, as a sheet loads them.
#[derive(Default)]
pub(crate) struct Loads {
    /// Each name a library's file exports, an interface or a net class
    /// such as `Pe`: the file a sheet loads it from.
    pub names: BTreeMap<String, String>,
    /// Each choice, by the text the design records: the file a sheet loads
    /// it from and the name it passes, `CHIP_0603`.
    pub choices: BTreeMap<String, (String, String)>,
}

/// The usage of `defined`, defined in the file a sheet loads as `label`:
/// its load line, any line that loads what the call's values need, and the
/// call. None for what a sheet does not call: a part record, a termination.
pub(crate) fn usage(label: &str, defined: &Defined, loads: &Loads) -> Option<String> {
    let name = &defined.name;
    if defined.kind == Kind::Interface {
        return Some(format!(
            "load(\"{label}\", \"{name}\")\n{name}(\"{}\")",
            name.to_lowercase()
        ));
    }
    let record = defined.record.as_ref()?;
    let mut needs = Needs::default();
    let call = match defined.kind {
        // A cord is a span a layout states between two jacks.
        Kind::Component if record["type"].get("cord").is_some() => {
            let (a, b) = cord_jacks(record)?;
            let mut args = vec![format!("a.{a}"), format!("b.{b}")];
            args.extend(taken(record, loads, &mut needs));
            call(name, "W1", &args)
        }
        Kind::Component => {
            let mut args = ports(record, &mut needs);
            args.extend(taken(record, loads, &mut needs));
            call(name, &designation(record, "A"), &args)
        }
        // A conductor is a span a layout states between the two ports it
        // joins; a cable of several conductors may leave its ends to the
        // sheet that finishes them.
        Kind::Conductor => {
            let mut args = vec!["a.p".to_owned(), "b.p".to_owned()];
            args.extend(taken(record, loads, &mut needs));
            call(name, "W1", &args)
        }
        Kind::Cable => call(name, "W1", &taken(record, loads, &mut needs)),
        Kind::Module => {
            // A module none of whose values can be written, one that takes
            // any interface, has no usage.
            let args: Vec<String> = (record["parameters"].as_array().into_iter().flatten())
                .filter(|p| !p["takes"].as_str().unwrap_or("").contains("default = "))
                // An io that is there when the configuration says so, as
                // its defaults leave it.
                .filter(|p| {
                    p["when"]
                        .as_str()
                        .is_none_or(|when| holds(when, record) == Some(true))
                })
                .map(|p| {
                    let key = p["name"].as_str()?;
                    let takes = p["takes"].as_str()?;
                    let takes = chosen(takes, record)?;
                    Some(format!(
                        "{key} = {}",
                        io_value(key, &takes, loads, &mut needs)?
                    ))
                })
                .collect::<Option<_>>()?;
            let made = match defined.line {
                // A sheet is made by Module(...), and its result called.
                None => format!("Module(\"{}\")", defined.id.as_deref()?),
                Some(_) => name.clone(),
            };
            let mut all = vec!["name = \"M1\"".to_owned()];
            all.extend(args);
            format!("{made}({})", all.join(", "))
        }
        _ => return None,
    };
    let load = match (defined.kind, defined.line) {
        (Kind::Module, None) => None,
        _ => Some(format!("load(\"{label}\", \"{name}\")")),
    };
    let lines: Vec<String> = (load.into_iter())
        .chain(needs.lines())
        .chain([call])
        .collect();
    Some(lines.join("\n"))
}

/// The jacks a cord's two plugs go into, by the name of the face each
/// mates, as `@pf/network.star` names it: `m8_a`, `rj45`.
fn cord_jacks(record: &Value) -> Option<(String, String)> {
    let ends = record["type"]["cord"]["ends"].as_array()?;
    let [a, b] = ends.as_slice() else {
        return None;
    };
    Some((face(a)?.to_lowercase(), face(b)?.to_lowercase()))
}

/// The name `@pf/network.star` gives a face: `RJ45` for the 8P8C one,
/// otherwise its family and its coding, `M12_D`.
fn face(end: &Value) -> Option<String> {
    match (end["family"].as_str()?, end["key"].as_str()) {
        ("8P8C", _) => Some("RJ45".to_owned()),
        (family, Some(key)) => Some(format!("{family}_{key}")),
        (_, None) => None,
    }
}

/// What a layout usage stands between, its schematic: the two parts `a`
/// and `b` the usage's span joins, each with the one place it lands on, on
/// one net of the span's domain; for a cord, the jacks its plugs mate.
/// None for a usage no layout writes, or one that lands on nothing: a
/// cable of several conductors.
pub fn ends(defined: &Defined) -> Option<String> {
    let record = defined.record.as_ref()?;
    let ty = &record["type"];
    let (load, group, port_a, port_b, net) = match defined.kind {
        Kind::Component => {
            let (a, b) = cord_jacks(record)?;
            let faces = [a.to_uppercase(), b.to_uppercase()];
            let names: Vec<String> = faces.iter().map(|f| format!("\"{f}\"")).collect();
            let jack = |name: &str, face: &str| {
                format!("\"{name}\": Jack(\"{face}\", face = {face}, optional = True)")
            };
            let jacks = if a == b {
                jack(&a, &faces[0])
            } else {
                format!("{}, {}", jack(&a, &faces[0]), jack(&b, &faces[1]))
            };
            (
                format!("load(\"@pf/network.star\", {})\n", names.join(", ")),
                format!("jacks = {{{jacks}}}"),
                a,
                b,
                "Link",
            )
        }
        // A function that makes conductors or cables: its example joins
        // `a.p` and `b.p` where a conductor it makes lands.
        Kind::Conductor | Kind::Function => {
            if defined.kind == Kind::Function && !makes_spans(record) {
                return None;
            }
            // A wire lands on what its port states it can be fixed with.
            let (group, net) = match ty["domain"].as_str() {
                Some("fluidic") => ("ports = {\"p\": Port(\"1\")}".to_owned(), "Line"),
                _ => (
                    "pins = {\"p\": Pin(\"1\")}, landing = {\"1\": Landing(source = \"a usage: no part behind it\")}".to_owned(),
                    "Net",
                ),
            };
            (String::new(), group, "p".to_owned(), "p".to_owned(), net)
        }
        _ => return None,
    };
    Some(format!(
        "\"\"\"What the usage's span stands between.\"\"\"\n\
         load(\"@pf/components.star\", \"ComponentType\", \"Jack\", \"Pin\", \"Port\")\n\
         load(\"@pf/generics.star\", \"PART\")\n\
         load(\"@pf/specs.star\", \"Landing\")\n{load}\
         END = ComponentType(\"usage.End\", parent = PART, {group})\n\
         joined = {net}(\"joined\")\n\
         a = END(\"A\", {port_a} = joined)\n\
         b = END(\"B\", {port_b} = joined)\n"
    ))
}

/// Whether a type-making function makes conductors or cables, spans a
/// layout sheet writes.
pub fn makes_spans(record: &Value) -> bool {
    (record["maker"]["kinds"].as_array())
        .is_some_and(|kinds| kinds.iter().any(|k| k == "conductor" || k == "cable"))
}

/// The names a usage's values call, by the file a sheet loads each from.
#[derive(Default)]
struct Needs(BTreeMap<String, Vec<String>>);

impl Needs {
    fn add(&mut self, file: &str, name: &str) {
        let names = self.0.entry(file.to_owned()).or_default();
        if !names.iter().any(|n| n == name) {
            names.push(name.to_owned());
        }
    }

    /// One load line a file.
    fn lines(&self) -> Vec<String> {
        (self.0.iter())
            .map(|(file, names)| {
                let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
                format!("load(\"{file}\", {})", names.join(", "))
            })
            .collect()
    }
}

fn call(name: &str, designation: &str, args: &[String]) -> String {
    let mut all = vec![format!("\"{designation}\"")];
    all.extend(args.iter().cloned());
    format!("{name}({})", all.join(", "))
}

/// Every port a part needs, by the parameter a call passes it as, in the
/// order its type states them, each given a net of its domain; and each
/// circuit the type requires, an instance of its interface, in place of
/// the ports it lands on. A circuit it does not require is left to its
/// ports: two circuits may share one, a channel's feed.
fn ports(record: &Value, needs: &mut Needs) -> Vec<String> {
    let ty = &record["type"];
    let mut args = vec![];
    let ports = ty["ports"].as_object();
    let required: Vec<&str> = (record["takes"].as_array().into_iter().flatten())
        .filter(|take| take[1] == true)
        .filter_map(|take| take[0].as_str())
        .collect();
    let circuits: Vec<(&String, &Value)> = (ty["circuits"].as_object().into_iter().flatten())
        .filter(|(parameter, _)| required.contains(&parameter.as_str()))
        .collect();
    let by_circuit: Vec<&str> = (circuits.iter())
        .flat_map(|(_, circuit)| circuit["fields"].as_array().into_iter().flatten())
        .filter_map(|field| field[1].as_str())
        .collect();
    let order: Vec<&str> = match ty["port_order"].as_array() {
        Some(order) => order.iter().filter_map(Value::as_str).collect(),
        None => ports
            .map(|p| p.keys().map(String::as_str).collect())
            .unwrap_or_default(),
    };
    let mut seen = vec![];
    for marking in order {
        let Some(port) = ports.and_then(|p| p.get(marking)) else {
            continue;
        };
        if port["optional"] == true || by_circuit.contains(&marking) {
            continue;
        }
        let parameter = port["parameter"].as_str().unwrap_or(marking);
        if seen.contains(&parameter) || !identifier(parameter) {
            continue;
        }
        seen.push(parameter);
        let net = match port["domain"].as_str() {
            Some("fluidic") => "Line",
            Some("network") => "Link",
            _ => "Net",
        };
        args.push(format!("{parameter} = {net}(\"{parameter}\")"));
    }
    for (parameter, circuit) in circuits {
        let (Some(interface), Some(declared)) =
            (circuit["interface"].as_str(), circuit["declared"].as_str())
        else {
            continue;
        };
        // Where the interface is declared, `@lib/file.star:52:17-48`: the
        // file a sheet loads it from.
        let file = declared.split(':').next().unwrap_or(declared);
        needs.add(file, interface);
        args.push(format!("{parameter} = {interface}(\"{parameter}\")"));
    }
    args
}

/// What a call states besides its ports that the type requires: a setting,
/// or a value it leaves open, each a value of its shape.
fn taken(record: &Value, loads: &Loads, needs: &mut Needs) -> Vec<String> {
    let attributes = &record["type"]["attributes"];
    (record["takes"].as_array().into_iter().flatten())
        .filter_map(|taken| {
            let key = taken[0].as_str()?;
            if taken[1] != true {
                return None;
            }
            let field = &attributes[key];
            let value = placeholder(key, &field["shape"], &field["allowed"], loads, needs)?;
            Some(format!("{key} = {value}"))
        })
        .collect()
}

/// A value of `shape` that evaluates: one of a quantity's unit, a range of
/// two, a rating, the first a choice allows.
fn placeholder(
    key: &str,
    shape: &Value,
    allowed: &Value,
    loads: &Loads,
    needs: &mut Needs,
) -> Option<String> {
    let unit = || {
        let symbol = shape["unit"].as_str()?;
        units::recorded(symbol).map(|u| u.name)
    };
    Some(match shape["shape"].as_str()? {
        "quantity" => format!("{}(1)", unit()?),
        "range" | "pair" => format!("({0}(1), {0}(2))", unit()?),
        "steps" => format!("[{0}(1), {0}(2)]", unit()?),
        "ratings" => {
            needs.add("@pf/ratings.star", "DC");
            "[DC(voltage = V(24))]".to_owned()
        }
        // A choice is the name its file exports, as a sheet passes it.
        "choice" => {
            let (file, name) = loads.choices.get(allowed.as_array()?.first()?.as_str()?)?;
            needs.add(file, name);
            name.clone()
        }
        "int" => "1".to_owned(),
        "float" => "1.0".to_owned(),
        "bool" => "True".to_owned(),
        "string" => format!("\"{key}\""),
        "list" => "[]".to_owned(),
        "dict" => "{}".to_owned(),
        "any" => {
            let of = shape["of"].as_array()?;
            return of
                .iter()
                .find_map(|one| placeholder(key, one, allowed, loads, needs));
        }
        _ => return None,
    })
}

/// What an io takes with its module's configuration as its defaults leave
/// it: `Supply230 if phases == 1 else Supply3PE` is `Supply230` where
/// `phases` defaults to 1.
fn chosen(takes: &str, record: &Value) -> Option<String> {
    let Some((then, rest)) = takes.split_once(" if ") else {
        return Some(takes.to_owned());
    };
    let (condition, otherwise) = rest.split_once(" else ")?;
    Some(
        if holds(condition, record)? {
            then
        } else {
            otherwise
        }
        .trim()
        .to_owned(),
    )
}

/// Whether `condition` holds with the module's configuration at its
/// defaults: one configuration value, compared with a literal or negated,
/// `phases == 1`, `outputs >= 2`, `not neutral`. None for anything else.
fn holds(condition: &str, record: &Value) -> Option<bool> {
    let default = |name: &str| {
        (record["parameters"].as_array()?.iter())
            .find(|p| p["name"] == name.trim() && p["declared"] == "config")
            .and_then(|p| {
                p["takes"]
                    .as_str()?
                    .split(", ")
                    .find_map(|part| part.strip_prefix("default = "))
            })
            .map(str::trim)
    };
    let number = |text: &str| text.trim().parse::<f64>().ok();
    for operator in [" == ", " != ", " >= ", " <= ", " > ", " < "] {
        if let Some((name, literal)) = condition.split_once(operator) {
            let value = default(name)?;
            if let ("==" | "!=", false) = (operator.trim(), number(value).is_some()) {
                return Some((value == literal.trim()) == (operator == " == "));
            }
            let (value, literal) = (number(value)?, number(literal)?);
            return Some(match operator.trim() {
                "==" => value == literal,
                "!=" => value != literal,
                ">=" => value >= literal,
                "<=" => value <= literal,
                ">" => value > literal,
                _ => value < literal,
            });
        }
    }
    match condition.trim().strip_prefix("not ") {
        Some(name) => Some(default(name)? == "False"),
        None => Some(default(condition)? == "True"),
    }
}

/// A value a module's io or config takes, by what its record says it takes:
/// a net of a domain, an interface's instance, a quantity of a unit.
fn io_value(key: &str, takes: &str, loads: &Loads, needs: &mut Needs) -> Option<String> {
    // `config("name", type)` says its name first.
    let mut said = takes.split(',').map(str::trim);
    let mut ty = said.next()?;
    if ty.starts_with('"') {
        ty = said.next()?;
    }
    if units::named(ty).is_some() {
        return Some(format!("{ty}(1)"));
    }
    Some(match ty {
        "int" => "1".to_owned(),
        "float" => "1.0".to_owned(),
        "bool" => "True".to_owned(),
        "str" => format!("\"{key}\""),
        // What any interface, any record or a list of what it does not
        // say fits is no value to write.
        "Interface" | "dict" | "list" => return None,
        _ => {
            if let Some(file) = loads.names.get(ty) {
                needs.add(file, ty);
            }
            format!("{ty}(\"{key}\")")
        }
    })
}

/// The name a usage gives what it places: the letter IEC 81346-2 gives
/// its class, by the most particular word of the tree it is under that has
/// one, then 1.
fn designation(record: &Value, fallback: &str) -> String {
    const LETTERS: &[(&str, &str)] = &[
        ("contactor", "K"),
        ("relay", "K"),
        ("controller", "K"),
        ("fuse", "F"),
        ("residual-current-device", "F"),
        ("surge-protective-device", "F"),
        ("switchgear", "Q"),
        ("valve", "Q"),
        ("terminal-block", "X"),
        ("connector", "X"),
        ("socket-outlet", "X"),
        ("control-device", "S"),
        ("indicator-light", "P"),
        ("signal-tower", "P"),
        ("power", "G"),
        ("transformer", "T"),
        ("drive", "T"),
        ("automation", "A"),
        ("instrument", "B"),
        ("vessel", "C"),
        ("enclosure", "U"),
        ("mounting", "U"),
        ("resistor", "R"),
        ("capacitor", "C"),
        ("inductor", "L"),
        ("diode", "D"),
        ("led", "D"),
        ("crystal", "Y"),
        ("ic", "U"),
    ];
    let kinds = record["aspects"]["part"]["kinds"].as_array();
    let letter = (kinds.into_iter().flatten().rev())
        .filter_map(Value::as_str)
        .find_map(|word| LETTERS.iter().find(|(w, _)| *w == word).map(|(_, l)| *l))
        .unwrap_or(fallback);
    format!("{letter}1")
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
