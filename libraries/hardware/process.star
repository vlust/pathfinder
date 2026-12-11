"""Reusable generic process equipment; product selection remains an engineering step."""
load("@pf/components.star", "ComponentType", "ConductorType", "Attribute", "Setting", "Signal", "makes")
load("@pf/generics.star", "FITTING", "LIMIT_SWITCH", "SENSOR", "SOLENOID_VALVE", "TUBE", "VALVE", "VESSEL")
load("@hardware/interfaces.star", "DigitalIn24V", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("@pf/specs.star", "Landing")

# The field devices here are generic, with no datasheet behind them: a
# conductor lands on their terminals, and nothing says how it ends there, so
# their landing states no form. A sheet states the termination, or a
# finding says that nothing does.
_GENERIC = Landing(source = "generic: no datasheet behind it")
load("@pf/symbols.star", "SolenoidValve", "Coil", "tank", "HandValve", "Regulator", "Supply", "Vent",
     "Transmitter", "LoopSource", "Rtd", "Well")

GasSupply = ComponentType("hardware.GasSupply", ports = ["port"],
    settings = {"pressure": Setting(bar, required = True)}, symbol = Supply)
# A hand valve's seat joins nothing: whether it is open is a state, and the
# design knows none, so a trace stops at it. How it is fitted is an attribute
# for a simulation to read.
IsolationValve = ComponentType("hardware.IsolationValve", parent = VALVE, ports = ["a", "b"],
    attributes = {"normally": Attribute(str, default = "open", allowed = ["open", "closed"],
        doc = "the position the valve is fitted in")},
    symbol = HandValve)
# A regulator joins nothing: the pressure behind it is not the pressure in
# front of it, so its inlet and outlet are two nodes, as across a fuse.
PressureRegulator = ComponentType("hardware.PressureRegulator", parent = VALVE, ports = ["inlet", "outlet"],
    settings = {"outlet_pressure": Setting(bar, required = True)}, symbol = Regulator)
NormallyClosedSolenoid = ComponentType("hardware.NormallyClosedSolenoid", parent = SOLENOID_VALVE,
    pins = {"A1": "A1", "A2": "A2",
            "coil": Signal(DigitalOut24V, out = "A1", ret = "A2", doc = "the 24 V coil, in one argument")},
    ports = ["a", "b"],
    part = Part(normally = "closed"),
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    landing = {"A1": _GENERIC, "A2": _GENERIC},
    doc = """Normally closed solenoid valve, energize to open.

    Ports a and b are the process line; A1 and A2 are the 24 V coil. The
    two domains share one physical valve but never join: the coil is not
    part of the process path. The seat joins nothing in the design, so a
    trace along the line stops at it; that it opens is a state.
    """)
VentBoundary = ComponentType("hardware.VentBoundary", ports = ["port"], symbol = Vent)
LimitSwitch = ComponentType("hardware.LimitSwitch", parent = LIMIT_SWITCH,
    pins = {"a": "1", "b": "2", "contact": Signal(DigitalIn24V, feed = "1", sig = "2")},
    landing = {"1": _GENERIC, "2": _GENERIC},
    doc = """Two-wire position switch reporting that a valve has reached an end position.

    It declares no continuity. An open switch joins nothing, so a drawing may
    not read a path through it; that it closes at all is what the switch is
    for, and a state, which the design does not know.
    """)
PressureTransmitter = ComponentType("hardware.PressureTransmitter", parent = SENSOR,
    pins = {"p": "1", "n": "2", "loop": Signal(Loop420, p = "1", n = "2")}, ports = ["process"],
    part = Part(measures = "pressure"), symbol = {"fluidic": Transmitter, "electrical": LoopSource},
    landing = {"1": _GENERIC, "2": _GENERIC})
Pt100Probe = ComponentType("hardware.Pt100Probe", parent = SENSOR,
    pins = {"p": "1", "n": "2", "rtd": Signal(Rtd2Wire, p = "1", n = "2")}, ports = ["well"],
    part = Part(measures = "temperature", element = "Pt100"), symbol = {"electrical": Rtd, "fluidic": Well},
    landing = {"1": _GENERIC, "2": _GENERIC},
    doc = "Temperature measurement at the tank well.")
def tank_type(wells):
    """A pressure vessel with nozzles N1, N2 and N4 and `wells` wells a
    probe reaches into, `well1` up.

    Args:
      wells: how many, 1 to 8.

    Examples:

    ```python
    tank_type(1)("TK1", N1 = Line("fill"), N2 = Line("gauge"))
    ```
    """
    if wells < 1 or wells > 8:
        fail("tank supports 1 to 8 wells")
    return ComponentType("hardware.Tank%d" % wells, parent = VESSEL,
        ports = ["N1", "N2", "N4"] + ["well%d" % (i + 1) for i in range(wells)],
        attributes = {"volume_l": Attribute(int, default = 50), "pn": Attribute(bar, default = bar(40))},
        symbol = tank(wells),
        # The vessel is one volume with several nozzles on it. A thermowell
        # is a closed pocket in the wall, so it is not part of that volume.
        nets = [{"name": "volume", "ports": ["N1", "N2", "N4"]}],
        doc = """A pressure vessel: one volume reached through nozzles N1, N2 and N4.

        What is on one nozzle sees the pressure at the others, so an
        instrument on N2 measures the tank. Each well is a pocket a probe
        reaches into and joins nothing.
        """)
tank_type = makes(VESSEL, tank_type)
Tube = ConductorType("hardware.Tube", parent = TUBE, domain = Line,
    settings = {"length": Setting(mm, required = True)},
    attributes = {"pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))})
Tee = ComponentType("hardware.Tee", parent = FITTING, ports = {"p1": "1", "p2": "2", "p3": "3"},
    attributes = {"pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    nets = [["1", "2", "3"]], draw = CONNECTION,
    doc = "A three-way fitting: three branches on one connected volume, drawn as the lines meeting.")
