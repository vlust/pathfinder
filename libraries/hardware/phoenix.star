"""Screw-terminated COMBICON cable/cable connectors, sourced 2026-09-21.

Product data: four positions in one row, 5.08 mm pitch, screw terminations.
IC is the inverted pin-contact counterpart to the MSTB socket-contact plug.
Cavities 1..4 are assembly-applied position IDs, not claimed moulded markings.
Faces are schematic grids: orientation and outline are not production drawings.
"""
load("@pf/components.star", "ComponentType", "Pin", "Contact")
load("@pf/representations.star", "connector_faces")
load("@pf/specs.star", "ContactSpec", "MatingInterface", "interface_id")

_FAMILY = "phoenix.COMBICON-MSTB-2.5-5.08-4"
_CAVITIES = ["1", "2", "3", "4"]

def _housing(mpn, role, contact_role, url):
    opposite = "receptacle" if role == "plug" else "plug"
    return ComponentType("phoenix." + mpn,
        pins = {"face" + c: Pin("face." + c, Net) for c in _CAVITIES} |
               {"back" + c: Pin("back." + c, Net) for c in _CAVITIES},
        part = Part(kind = "pluggable-terminal", manufacturer = "Phoenix Contact", mpn = mpn),
        datasheet = url,
        links = [Contact("face." + c, "back." + c, kind = "contact") for c in _CAVITIES],
        representations = connector_faces("phoenix." + mpn, _CAVITIES, 4,
            pitch = 5.08, keyed = False, mating_port = "face.", wire_port = "back.",
            source = "Schematic grid at catalogue pitch; assembly position IDs 1..4; not a manufacturer orientation drawing"),
        mating = MatingInterface(family = _FAMILY, role = role, cavities = _CAVITIES,
            mates_with = [interface_id(_FAMILY, opposite)],
            correspondence = {c: c for c in _CAVITIES},
            contacts = {c: ContactSpec(role = contact_role, termination = "screw",
                # Selected sizes within the catalogue's AWG 24..12 and
                # flexible 0.2..2.5 mm2 ranges, not a complete acceptance list.
                accepts = [awg(24), mm2(0.5)], source = url) for c in _CAVITIES},
            terminations = {c: "back." + c for c in _CAVITIES}, source = url),
        doc = """Four-position screw connector for a free-hanging cable/cable joint.
        Apply position labels 1..4 consistently to the mating pair. The model
        records electrical correspondence, not mounting or strain relief.
        Insulation diameter acceptance is not stated; validation retains that
        missing information. No switching under voltage or load is specified.
        """)

MSTB4 = _housing("1757035", "receptacle", "socket",
    "https://www.phoenixcontact.com/en-pc/products/printed-circuit-board-connector-mstb-25-4-st-508-1757035")
IC4 = _housing("1786190", "plug", "pin",
    "https://www.phoenixcontact.com/en-sg/products/pcb-plug-ic-25-4-st-508-1786190")
