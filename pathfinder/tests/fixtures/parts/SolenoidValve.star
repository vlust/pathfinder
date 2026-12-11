"""Reduced normally closed solenoid valve: two coil pins, two fluid ports.

No net of the valve's own joins the coil or the fluid ports: as shipped it is
closed, and the coil is not part of the process path.
"""
load("@pf/components.star", "part_with")
load("@pf/generics.star", "SOLENOID_VALVE")

valve = Component(
    name = "FV-101",
    ports = {
        "1": Net("coil_positive"),
        "2": Net("coil_return"),
        "a": Line("inlet"),
        "b": Line("outlet"),
    },
    attributes = {"tag": "FV-101", "normally_closed": True, "pn": bar(16), "dn": DN(2)},
    aspects = {"part": part_with(SOLENOID_VALVE, manufacturer = "Bürkert", mpn = "6013-A-2,0-FKM-MS-G1/4-24VDC")},
)
