"""Reusable generic process equipment; product selection remains an engineering step."""
load("@pf/components.star", "ComponentType", "ConductorType", "Attribute", "Pin")
load("@pf/conditions.star", "energised", "state")
load("@pf/symbols.star", "Valve", "Coil", "tank", "HandValve", "Regulator", "Supply", "Vent",
     "Transmitter", "LoopSource", "Rtd", "Well")

GasSupply = ComponentType("hardware.GasSupply", pins = {"port": Line},
    attributes = {"pressure": Attribute(bar, required = True)}, symbol = Supply)
# A hand valve's line runs through its seat when it is open. It is fitted
# open unless an instance says `open = False`.
IsolationValve = ComponentType("hardware.IsolationValve", pins = {"a": Line, "b": Line},
    states = {"open": True},
    nets = [{"name": "seat", "ports": ["a", "b"], "when": state("open")}],
    part = Part(kind = "hand-valve"), symbol = HandValve)
# Gas flows through a regulator, so its inlet and outlet are one node; the
# pressure behind it is not the pressure in front of it, so they are two
# potentials, as across a fuse.
PressureRegulator = ComponentType("hardware.PressureRegulator", pins = {"inlet": Line, "outlet": Line},
    nets = [["inlet", "outlet"]], separates = True,
    attributes = {"outlet_pressure": Attribute(bar, required = True)}, part = Part(kind = "regulator"), symbol = Regulator)
NormallyClosedSolenoid = ComponentType("hardware.NormallyClosedSolenoid",
    pins = {"a": Line, "b": Line, "A1": Net, "A2": Net}, part = Part(kind = "solenoid-valve"),
    symbol = {"fluidic": Valve, "electrical": Coil},
    # The seat joins the line only while the coil carries current.
    nets = [{"name": "seat", "ports": ["a", "b"], "when": energised("A1", "A2")}],
    doc = """Normally closed solenoid valve, energize to open.

    Ports a and b are the process line; A1 and A2 are the 24 V coil. The
    two domains share one physical valve but never join: the coil is not
    part of the process path. The seat joins a to b while the coil is
    energised, a net with a condition, so it is no part of what is always
    joined and is followed in a state that energises the coil.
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
        part = {"kind": "tank"}, part_attributes = {"volume_l": "volume_l", "pn": "pn"}, symbol = tank(wells),
        # The vessel is one volume with several nozzles on it. A thermowell
        # is a closed pocket in the wall, so it is not part of that volume.
        nets = [{"name": "volume", "ports": ["N1", "N2", "N4"]}],
        doc = """A pressure vessel: one volume reached through nozzles N1, N2 and N4.

        What is on one nozzle sees the pressure at the others, so an
        instrument on N2 measures the tank. Each well is a pocket a probe
        reaches into and joins nothing.
        """)
Tube = ConductorType("hardware.Tube", domain = Line,
    attributes = {"length": Attribute(mm, required = True), "pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    part = {"kind": "tube"}, part_attributes = {"dn": "dn", "pn": "pn"})
Tee = ComponentType("hardware.Tee", pins = {"p1": Pin("1", Line), "p2": Pin("2", Line), "p3": Pin("3", Line)},
    attributes = {"pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    part = {"kind": "tee"}, part_attributes = {"dn": "dn", "pn": "pn"},
    nets = [["1", "2", "3"]],
    doc = "A three-way fitting: three branches on one connected volume.")
