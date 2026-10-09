"""Reduced normally closed solenoid valve: two coil pins, two fluid ports.

No unconditional segment joins the coil or the fluid ports. Behaviour and
fittings will be introduced in later language phases.
"""

valve = Component(
    name = "FV-101",
    pins = {
        "1": Net("coil_positive"),
        "2": Net("coil_return"),
        "a": Line("inlet"),
        "b": Line("outlet"),
    },
    part = Part(manufacturer = "Bürkert", mpn = "6013-A-2,0-FKM-MS-G1/4-24VDC"),
    tag = "FV-101",
    attributes = {"normally_closed": True, "pn": bar(16), "dn": DN(2)},
)
