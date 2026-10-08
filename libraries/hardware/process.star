"""Reusable generic process equipment; product selection remains an engineering step."""
load("@pf/components.star", "ComponentType", "Attribute", "Pin", "Conductor")
load("@pf/symbols.star", "Valve", "Coil", "tank", "HandValve", "Regulator", "Supply", "Vent",
     "Transmitter", "LoopSource", "Rtd", "Well")

GasSupply = ComponentType("hardware.GasSupply", pins = {"port": Line},
    attributes = {"pressure": Attribute(bar, required = True)}, symbol = Supply)
IsolationValve = ComponentType("hardware.IsolationValve", pins = {"a": Line, "b": Line},
    part = Part(kind = "hand-valve"), symbol = HandValve)
PressureRegulator = ComponentType("hardware.PressureRegulator", pins = {"inlet": Line, "outlet": Line},
    attributes = {"outlet_pressure": Attribute(bar, required = True)}, part = Part(kind = "regulator"), symbol = Regulator)
NormallyClosedSolenoid = ComponentType("hardware.NormallyClosedSolenoid",
    pins = {"a": Line, "b": Line, "A1": Net, "A2": Net}, part = Part(kind = "solenoid-valve"),
    symbol = {"fluidic": Valve, "electrical": Coil},
    doc = """Normally closed solenoid valve, energize to open.

    Ports a and b are the process line; A1 and A2 are the 24 V coil. The
    two domains share one physical valve but never join: a closed valve
    carries no continuity, and the coil is not part of the process path.
    """)
VentBoundary = ComponentType("hardware.VentBoundary", pins = {"port": Line}, symbol = Vent)
LimitSwitch = ComponentType("hardware.LimitSwitch", pins = {"a": Pin("1", Net), "b": Pin("2", Net)},
    part = Part(kind = "limit-switch"),
    doc = """Two-wire position switch reporting that a valve has reached an end position.

    It declares no continuity. An open switch joins nothing, so a drawing may
    not read a path through it; that it closes at all is what the switch is
    for, not something the graph can assume.
    """)
PressureTransmitter = ComponentType("hardware.PressureTransmitter", pins = {"process": Line, "p": Pin("1", Net), "n": Pin("2", Net)},
    part = Part(kind = "pressure-transmitter"), symbol = {"fluidic": Transmitter, "electrical": LoopSource})
Pt100Probe = ComponentType("hardware.Pt100Probe", pins = {"p": Pin("1", Net), "n": Pin("2", Net), "well": Line},
    part = Part(kind = "Pt100-probe"), symbol = {"electrical": Rtd, "fluidic": Well},
    doc = "Temperature measurement at the tank well.")
def tank_type(wells):
    if wells < 1 or wells > 8:
        fail("tank supports 1 to 8 wells")
    return ComponentType("hardware.Tank%d" % wells,
        pins = {"N1": Line, "N2": Line, "N4": Line} | {"well%d" % (i + 1): Line for i in range(wells)},
        attributes = {"volume_l": Attribute(int, default = 50), "pn": Attribute(bar, default = bar(40))},
        part = {"kind": "tank"}, part_attributes = {"volume_l": "volume_l", "pn": "pn"}, symbol = tank(wells))
Tube = ComponentType("hardware.Tube", pins = {"a": Line, "b": Line},
    attributes = {"length": Attribute(mm, required = True), "pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    part = {"kind": "tube"}, part_attributes = {"dn": "dn", "pn": "pn"},
    links = [Conductor("a", "b", kind = "tube", attributes = {"length": "length"})])
