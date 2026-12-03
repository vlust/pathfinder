//! What a board's layout does not build, as findings: the explicit stage
//! reports and never repairs.
//!
//! - `board-layout`: the board has no layout file yet.
//! - `board-netlist`: a pad's KiCad net puts it with ports of another net
//!   of the board, or keeps it from its own (see [`crate::nets`] for what a
//!   net of the board is). The layout is behind the sheet: `pf zen` writes
//!   the package again and `pcb layout` brings the board up to it.
//! - `board-routing`: a node whose pads copper does not yet join, with how
//!   many connections are missing (see [`crate::copper`] for what counts as
//!   joined).
//! - `board-short`: copper that joins pads of different nodes.
//! - `board-outline`: a board with no outline, an edge that does not close,
//!   or a part whose pads are not all on the board.
//! - `board-placement`: a part of the board with no footprint.
//!
//! Each names subjects a reader can select: the board and its parts by
//! instance path, pads by the ports they are, a node by its net.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{Finding, Outcome};
use pf_ir::Design;

use crate::layout::BoardLayout;

/// The checks this crate concludes, each about one board.
pub const CHECKS: [&str; 6] = [
    "board-layout",
    "board-netlist",
    "board-routing",
    "board-short",
    "board-outline",
    "board-placement",
];

/// A board nobody has laid out: one finding that says so, and how to make
/// its layout.
pub fn without_layout(design: &Design, board: &str, expected: &str) -> Finding {
    Finding::new(
        &design.index(),
        "board-layout",
        board,
        Outcome::Insufficient,
        vec![board.to_owned()],
        format!(
            "{board} has no layout yet ({expected}): `pf zen` writes its package and `pcb layout` makes the board"
        ),
    )
}

/// A path or id below the board, without the board's own path.
fn local<'a>(board: &str, id: &'a str) -> &'a str {
    id.strip_prefix(board)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(id)
}

/// A node by its name in the sheet: what follows `net:` in its id.
fn named(node: &str) -> &str {
    node.rsplit_once("net:").map_or(node, |(_, name)| name)
}

/// The net a node is named by, a subject a reader can select.
fn net_of(node: &str) -> String {
    node.strip_prefix("node:").unwrap_or(node).to_owned()
}

fn list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let items: Vec<&str> = items.into_iter().collect();
    match items.len() {
        0 => String::new(),
        1 => items[0].to_owned(),
        n => format!("{} and {}", items[..n - 1].join(", "), items[n - 1]),
    }
}

/// Everything the layout of one board does not build.
pub fn findings(design: &Design, layout: &BoardLayout) -> Vec<Finding> {
    let index = design.index();
    let board = layout.assembly.as_str();
    let mut found = vec![];
    let mut finding = |check: &str, id: String, outcome, subjects: Vec<String>, message: String| {
        found.push(Finding::new(&index, check, id, outcome, subjects, message));
    };
    let pads: Vec<_> = (layout.footprints.iter())
        .flat_map(|f| f.pads.iter().map(move |p| (f, p)))
        .collect();

    // The netlist: a KiCad net is one net of the board, and a net of the
    // board one KiCad net.
    let sheet_nets = crate::nets::of_ports(design, board);
    let mut wrong = 0;
    let mut by_net: BTreeMap<&str, BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
    let mut by_sheet: BTreeMap<&str, BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
    for (footprint, pad) in &pads {
        let on = pad.port.as_ref().and_then(|p| sheet_nets.get(p));
        match (&pad.port, on) {
            (Some(port), Some(own)) => {
                let node = own.as_str();
                let net = pad.net.as_deref().unwrap_or("");
                if !net.is_empty() {
                    (by_net.entry(net).or_default().entry(node).or_default()).push(port);
                }
                (by_sheet.entry(node).or_default().entry(net).or_default()).push(port);
            }
            _ => {
                // A pad on a net with others that is no port of its part.
                let shared = pad.net.as_ref().is_some_and(|net| {
                    pads.iter()
                        .filter(|(_, p)| p.net.as_ref() == Some(net))
                        .count()
                        > 1
                });
                if let (Some(instance), true) = (&footprint.instance, shared) {
                    wrong += 1;
                    finding(
                        "board-netlist",
                        format!("{board}#{}.{}", footprint.reference, pad.number),
                        Outcome::Fail,
                        vec![instance.clone()],
                        format!(
                            "pad {} of {} is on net {} in the layout, and {} has no port {}: the sheet does not say what it is",
                            pad.number,
                            footprint.reference,
                            pad.net.as_deref().unwrap_or_default(),
                            local(board, instance),
                            pad.number
                        ),
                    );
                }
            }
        }
    }
    let behind =
        "the layout is behind the sheet: `pf zen` and then `pcb layout` bring it up to date";
    for (net, nodes) in &by_net {
        if nodes.len() < 2 {
            continue;
        }
        wrong += 1;
        let groups: Vec<String> = (nodes.iter())
            .map(|(node, ports)| {
                format!(
                    "{} ({})",
                    list(ports.iter().map(|p| local(board, p))),
                    named(node)
                )
            })
            .collect();
        finding(
            "board-netlist",
            format!("{board}#{net}"),
            Outcome::Fail,
            nodes.values().flatten().map(|p| (*p).to_owned()).collect(),
            format!(
                "net {net} joins {}, which the sheet keeps apart; {behind}",
                list(groups.iter().map(String::as_str))
            ),
        );
    }
    for (node, nets) in &by_sheet {
        if nets.len() < 2 {
            continue;
        }
        wrong += 1;
        let groups: Vec<String> = (nets.iter())
            .map(|(net, ports)| {
                let on = if net.is_empty() {
                    "no net".to_owned()
                } else {
                    format!("net {net}")
                };
                format!("{} on {on}", list(ports.iter().map(|p| local(board, p))))
            })
            .collect();
        let mut subjects = vec![(*node).to_owned()];
        subjects.extend(nets.values().flatten().map(|p| (*p).to_owned()));
        finding(
            "board-netlist",
            format!("{board}#node:{node}"),
            Outcome::Fail,
            subjects,
            format!(
                "the sheet joins {} on {}, and the layout has {}; {behind}",
                list(nets.values().flatten().map(|p| local(board, p))),
                named(node),
                list(groups.iter().map(String::as_str))
            ),
        );
    }
    if wrong == 0 {
        finding(
            "board-netlist",
            board.to_owned(),
            Outcome::Pass,
            vec![board.to_owned()],
            format!("every pad of {board} is on the KiCad net of its port's net"),
        );
    }

    // Routing: what copper leaves apart.
    let mut missing: BTreeMap<&str, Vec<&crate::layout::Airwire>> = BTreeMap::new();
    for wire in &layout.ratsnest {
        missing.entry(wire.node.as_str()).or_default().push(wire);
    }
    for (node, wires) in &missing {
        let ports: BTreeSet<&str> = (wires.iter())
            .flat_map(|w| w.ports.iter().map(String::as_str))
            .collect();
        let pairs: Vec<String> = (wires.iter())
            .map(|w| {
                format!(
                    "{} to {}",
                    local(board, &w.ports[0]),
                    local(board, &w.ports[1])
                )
            })
            .collect();
        let mut subjects = vec![net_of(node)];
        subjects.extend(ports.iter().map(|p| (*p).to_owned()));
        let n = wires.len();
        finding(
            "board-routing",
            format!("{board}#{node}"),
            Outcome::Fail,
            subjects,
            format!(
                "{} is in {} pieces of copper: {n} connection{} missing ({})",
                named(node),
                n + 1,
                if n == 1 { " is" } else { "s are" },
                list(pairs.iter().map(String::as_str))
            ),
        );
    }
    if missing.is_empty() {
        finding(
            "board-routing",
            board.to_owned(),
            Outcome::Pass,
            vec![board.to_owned()],
            format!("copper joins the pads of every node of {board}"),
        );
    }

    // Shorts: copper that joins what the sheet keeps apart.
    for short in &layout.shorts {
        let mut subjects: Vec<String> = short.nodes.iter().map(|n| net_of(n)).collect();
        subjects.extend(short.ports.iter().cloned());
        finding(
            "board-short",
            format!("{board}#{}", short.nodes.join("+")),
            Outcome::Fail,
            subjects,
            format!(
                "one piece of copper joins {}, of {}",
                list(short.ports.iter().map(|p| local(board, p))),
                list(short.nodes.iter().map(|n| named(n)))
            ),
        );
    }

    if layout.shorts.is_empty() {
        finding(
            "board-short",
            board.to_owned(),
            Outcome::Pass,
            vec![board.to_owned()],
            format!("no copper of {board} joins pads of two nodes"),
        );
    }

    // The outline, and what lies outside it.
    let outer: Vec<&[[f64; 2]]> = (layout.outline.iter())
        .filter(|c| !c.hole)
        .map(|c| c.points.as_slice())
        .collect();
    if let Some(open) = layout.unclosed.first() {
        finding(
            "board-outline",
            board.to_owned(),
            Outcome::Fail,
            vec![board.to_owned()],
            format!(
                "the Edge.Cuts of {board} is open at ({:.3}, {:.3}), so it has no outline and whether its parts are on it is not known",
                open[0], open[1]
            ),
        );
    } else if outer.is_empty() {
        finding(
            "board-outline",
            board.to_owned(),
            Outcome::Insufficient,
            vec![board.to_owned()],
            format!("{board} has no outline: nothing is drawn on its Edge.Cuts"),
        );
    } else {
        let on_board = |p: [f64; 2]| {
            let depth = (layout.outline.iter())
                .filter(|contour| crate::geometry::inside(p, &contour.points))
                .count();
            depth % 2 == 1
        };
        let outside: Vec<&crate::layout::Footprint> = (layout.footprints.iter())
            .filter(|f| f.instance.is_some())
            .filter(|f| {
                let mut points: Vec<[f64; 2]> = f.pads.iter().map(|p| p.at).collect();
                if points.is_empty() {
                    points.push(f.at);
                }
                !points.into_iter().all(on_board)
            })
            .collect();
        if outside.is_empty() {
            finding(
                "board-outline",
                board.to_owned(),
                Outcome::Pass,
                vec![board.to_owned()],
                format!("every part of {board} lies within its outline"),
            );
        } else {
            let names: Vec<&str> = outside.iter().map(|f| f.reference.as_str()).collect();
            finding(
                "board-outline",
                board.to_owned(),
                Outcome::Fail,
                outside.iter().filter_map(|f| f.instance.clone()).collect(),
                format!(
                    "{} {} not within the outline of {board}",
                    list(names),
                    if outside.len() == 1 { "is" } else { "are" }
                ),
            );
        }
    }

    // Placement: what has no footprint.
    if layout.unplaced.is_empty() {
        finding(
            "board-placement",
            board.to_owned(),
            Outcome::Pass,
            vec![board.to_owned()],
            format!("every part of {board} has a footprint on the board"),
        );
    } else {
        finding(
            "board-placement",
            board.to_owned(),
            Outcome::Insufficient,
            layout.unplaced.clone(),
            format!(
                "{} {} no footprint on the board, so {} not placed: `pf zen` and `pcb layout` add {}",
                list(layout.unplaced.iter().map(|p| local(board, p))),
                if layout.unplaced.len() == 1 { "has" } else { "have" },
                if layout.unplaced.len() == 1 { "it is" } else { "they are" },
                if layout.unplaced.len() == 1 { "it" } else { "them" },
            ),
        );
    }
    found
}
