//! A printed circuit board: written as a Pathfinder sheet, laid out with
//! Diode's `pcb`, and read back as what was built.
//!
//! This is the assembly crate for boards, at the explicit stage: it builds
//! exactly the layout a KiCad board file describes, and reports what that
//! file does not: a part with no footprint on it, a node no copper joins.
//! It places and routes nothing on its own.
//!
//! # The seam
//!
//! The sheet is the source. A board is a module that says `Board()`, and
//! each part on it states a footprint (the [`Footprint`] aspect). From the
//! evaluated design this crate writes a Zener package ([`zen`]) beside the
//! sheet, `<sheet>.pcb/`: a `pcb.toml`, the board as `<stem>.zen`, and the
//! footprints it names. Nothing in it is authored; `pf zen` rewrites it.
//!
//! `pcb layout <stem>.zen` then makes or updates the KiCad board,
//! `<sheet>.pcb/layout/<stem>.kicad_pcb`, keeping what is already placed and
//! routed. That file is the layout, as a cabinet's `.layout.json` is: placed
//! by hand, in KiCad, or by an agent, and read by a build ([`layout`]) with
//! no KiCad and no `pcb` installed.
//!
//! So the two tools meet in files, and Pathfinder runs neither `pcb` nor
//! KiCad. A footprint carries its STEP model inside it, as Diode's do
//! (`pcb embed-step`), so the board file is all a build needs for the 3D
//! scene too.
//!
//! # Which footprint is which part
//!
//! `pcb` writes on every footprint a `Path` property: the Zener instance
//! path, names joined by dots from the board down. [`zener_path`] is the
//! path the package gives an instance, and [`instance_at`] the instance a
//! footprint's `Path` names. A pad's number is the marking of the port it
//! is: the physical name its type states (`pins = {"vdd": "4"}`).
//!
//! A KiCad net is not matched by name. It is the node its pads' ports are
//! on, so the copper of a board is followed with the wires outside it.
pub mod check;
pub mod copper;
mod geometry;
pub mod layout;
mod nets;
pub mod scene;
pub mod zen;

use pf_ir::{Design, Instance};
use serde::{Deserialize, Serialize};

/// The `footprint` aspect of a component: how it is realised on a board.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Footprint {
    /// The `.kicad_mod` file, as `load()` names a file: `@hardware/footprints/SOIC-8.kicad_mod`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file: Option<String>,
    /// The Zener module that makes this part, where one does: a generic of
    /// Diode's standard library, which then chooses the footprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub generic: Option<Generic>,
}

/// A part made by a Zener module instead of a bare `Component`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Generic {
    /// The module, as Zener loads it: `@stdlib/generics/Resistor.zen`.
    pub module: String,
    /// Its arguments other than `name` and its pins, as Zener takes them.
    #[serde(default)]
    // An aspect is read as it was written, and it may leave this out.
    #[ts(optional, as = "Option<_>")]
    pub args: std::collections::BTreeMap<String, serde_json::Value>,
    /// Its io for each port marking: `{"1": "P1", "2": "P2"}`.
    pub pins: std::collections::BTreeMap<String, String>,
    /// The Zener net type an io takes where it is not `Net`, by io:
    /// `{"A": "Ground"}` for the anode of Zener's unidirectional `Tvs`. The
    /// board's net is cast to it where it is passed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub nets: std::collections::BTreeMap<String, String>,
}

/// The directory of the Zener package of the board a sheet describes,
/// beside the sheet: `vehicle/avionics/flight-computer.star` gives
/// `vehicle/avionics/flight-computer.pcb`.
pub fn package_dir(sheet: &str) -> String {
    format!("{}.pcb", sheet.strip_suffix(".star").unwrap_or(sheet))
}

/// The name of a sheet's board in Zener and in KiCad: the sheet's file name
/// without its extension. Every instance of the sheet is that one board.
pub fn board_name(sheet: &str) -> &str {
    let file = sheet.rsplit('/').next().unwrap_or(sheet);
    file.strip_suffix(".star").unwrap_or(file)
}

/// The KiCad board a sheet's layout is, as `pcb layout` names it.
pub fn layout_file(sheet: &str) -> String {
    format!(
        "{}/layout/{}.kicad_pcb",
        package_dir(sheet),
        board_name(sheet)
    )
}

/// The Zener instance path of an instance on a board: its names below the
/// board, joined by dots. None for an instance that is not below `board`.
pub fn zener_path(board: &str, instance: &str) -> Option<String> {
    let below = instance.strip_prefix(board)?.strip_prefix('/')?;
    Some(below.replace('/', "."))
}

/// The instance a footprint's `Path` names on a board. A generic of Zener's
/// standard library is a module around one component, so its footprint's
/// path is one name longer than the instance's (`R1.R`): the longest
/// leading part of the path that is an instance stands.
pub fn instance_at<'a>(design: &'a Design, board: &str, path: &str) -> Option<&'a Instance> {
    let mut names: Vec<&str> = path.split('.').collect();
    while !names.is_empty() {
        let at = format!("{board}/{}", names.join("/"));
        if let Some(found) = design.instances.iter().find(|one| one.path == at) {
            return Some(found);
        }
        names.pop();
    }
    None
}
