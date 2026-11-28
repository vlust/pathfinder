"""Reusable generic process equipment; product selection remains an engineering step."""
load("@pf/components.star", "ComponentType", "ConductorType", "Attribute", "Pins")
load("@hardware/interfaces.star", "DigitalIn24V", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("@pf/specs.star", "Landing")
load("@pf/sim.star", "A", "Behaviour", "Drive", "Measure", "Model", "Pt100", "attribute", "from_medium", "ohm")

# The field devices here are generic, with no datasheet behind them: a
# conductor lands on their terminals, and nothing says how it ends there, so
# their landing states no form. A sheet states the termination, or a
# finding says that nothing does.
_GENERIC = Landing(source = "generic: no datasheet behind it")
load("@pf/symbols.star", "SolenoidValve", "Coil", "tank", "HandValve", "Regulator", "Supply", "Vent",
     "Transmitter", "LoopSource", "Rtd", "Well")

GasSupply = ComponentType("hardware.GasSupply", ports = ["port"],
    attributes = {"pressure": Attribute(bar, required = True)}, symbol = Supply)
# A hand valve's seat joins nothing: whether it is open is a state, and the
# design knows none, so a trace stops at it. How it is fitted is an attribute
# for a simulation to read.
IsolationValve = ComponentType("hardware.IsolationValve", ports = ["a", "b"],
    attributes = {"normally": Attribute(str, default = "open", allowed = ["open", "closed"],
        doc = "the position the valve is fitted in")},
    part = Part(kind = "hand-valve"), symbol = HandValve)
# A regulator joins nothing: the pressure behind it is not the pressure in
# front of it, so its inlet and outlet are two nodes, as across a fuse.
PressureRegulator = ComponentType("hardware.PressureRegulator", ports = ["inlet", "outlet"],
    attributes = {"outlet_pressure": Attribute(bar, required = True)}, part = Part(kind = "regulator"), symbol = Regulator)
NormallyClosedSolenoid = ComponentType("hardware.NormallyClosedSolenoid",
    pins = {"A1": "A1", "A2": "A2",
            "coil": Pins(DigitalOut24V, out = "A1", ret = "A2", doc = "the 24 V coil, in one argument")},
    ports = ["a", "b"],
    part = Part(kind = "solenoid-valve", normally = "closed"),
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    landing = {"A1": _GENERIC, "A2": _GENERIC},
    # Generic: every value is assumed.
    model = Model(
        fluidic = Behaviour("PF.Fluid.SolenoidValve", ports = {"a": "a", "b": "b"},
            params = {"Kv": 2, "rho": from_medium("rho")}, inputs = ["drive"],
            show = {"position": "pos", "flow": "m"}),
        electrical = Behaviour("PF.Electrical.Coil", ports = {"p": "A1", "n": "A2"},
            params = {"R": ohm(60), "pull_in": A(0.3), "drop_out": A(0.05)}, outputs = ["drive"]),
        circuits = {"coil": Drive("drive")}),
    doc = """Normally closed solenoid valve, energize to open.

    Ports a and b are the process line; A1 and A2 are the 24 V coil. The
    two domains share one physical valve but never join: the coil is not
    part of the process path. The seat joins nothing in the design, so a
    trace along the line stops at it; that it opens is a state.
    """)
VentBoundary = ComponentType("hardware.VentBoundary", ports = ["port"], symbol = Vent,
    model = Model(fluidic = Behaviour("PF.Fluid.Vent", ports = {"port": "port"})))
LimitSwitch = ComponentType("hardware.LimitSwitch",
    pins = {"a": "1", "b": "2", "contact": Pins(DigitalIn24V, feed = "1", sig = "2")},
    part = Part(kind = "limit-switch"), landing = {"1": _GENERIC, "2": _GENERIC},
    doc = """Two-wire position switch reporting that a valve has reached an end position.

    It declares no continuity. An open switch joins nothing, so a drawing may
    not read a path through it; that it closes at all is what the switch is
    for, and a state, which the design does not know.
    """)
PressureTransmitter = ComponentType("hardware.PressureTransmitter",
    pins = {"p": "1", "n": "2", "loop": Pins(Loop420, p = "1", n = "2")}, ports = ["process"],
    part = Part(kind = "pressure-transmitter"), symbol = {"fluidic": Transmitter, "electrical": LoopSource},
    landing = {"1": _GENERIC, "2": _GENERIC},
    # Generic: a 0 to 16 bar gauge range is assumed.
    model = Model(
        fluidic = Behaviour("PF.Fluid.PressureTransmitter", ports = {"process": "process"},
            outputs = ["pv"], show = {"pressure": "process.p"}),
        electrical = Behaviour("PF.Electrical.LoopTransmitter", ports = {"p": "1", "n": "2"},
            params = {"lo": bar(0), "hi": bar(16)}, inputs = ["pv"]),
        circuits = {"loop": Measure("pv", lo = bar(0), hi = bar(16))}))
Pt100Probe = ComponentType("hardware.Pt100Probe",
    pins = {"p": "1", "n": "2", "rtd": Pins(Rtd2Wire, p = "1", n = "2")}, ports = ["well"],
    part = Part(kind = "Pt100-probe"), symbol = {"electrical": Rtd, "fluidic": Well},
    landing = {"1": _GENERIC, "2": _GENERIC},
    model = Model(
        fluidic = Behaviour("PF.Fluid.Pt100Probe", ports = {"well": "well"}, outputs = ["T"],
            show = {"temperature": "T"}),
        electrical = Behaviour("PF.Electrical.Pt100", ports = {"p": "1", "n": "2"}, inputs = ["T"]),
        circuits = {"rtd": Pt100("T")}),
    doc = "Temperature measurement at the tank well.")
def tank_type(wells):
    if wells < 1 or wells > 8:
        fail("tank supports 1 to 8 wells")
    return ComponentType("hardware.Tank%d" % wells,
        ports = ["N1", "N2", "N4"] + ["well%d" % (i + 1) for i in range(wells)],
        attributes = {"volume_l": Attribute(int, default = 50), "pn": Attribute(bar, default = bar(40))},
        part = {"kind": "tank"}, part_attributes = {"volume_l": "volume_l", "pn": "pn"}, symbol = tank(wells),
        # The vessel is one volume with several nozzles on it. A thermowell
        # is a closed pocket in the wall, so it is not part of that volume.
        nets = [{"name": "volume", "ports": ["N1", "N2", "N4"]}],
        # The model tells the nozzles apart, which the volume's net does not:
        # liquid at N1, gas at N2 and N4. Its first well carries the
        # temperature; flash and boil-off are assumed.
        model = Model(fluidic = Behaviour("PF.Fluid.Tank",
            ports = {"n1": "N1", "n2": "N2", "n4": "N4", "well": "well1"},
            params = {"V": attribute("volume_l", scale = 0.001), "rho": from_medium("rho"),
                      "R_gas": from_medium("R_gas"), "T_boil": from_medium("T_boil"),
                      "h_vap": from_medium("h_vap")},
            show = {"level": "level", "pressure": "p", "temperature": "T"})),
        doc = """A pressure vessel: one volume reached through nozzles N1, N2 and N4.

        What is on one nozzle sees the pressure at the others, so an
        instrument on N2 measures the tank. Each well is a pocket a probe
        reaches into and joins nothing.
        """)
Tube = ConductorType("hardware.Tube", domain = Line,
    attributes = {"length": Attribute(mm, required = True), "pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    part = {"kind": "tube"}, part_attributes = {"dn": "dn", "pn": "pn"})
Tee = ComponentType("hardware.Tee", ports = {"p1": "1", "p2": "2", "p3": "3"},
    attributes = {"pn": Attribute(bar, required = True), "dn": Attribute(DN, default = DN(6))},
    part = {"kind": "tee"}, part_attributes = {"dn": "dn", "pn": "pn"},
    nets = [["1", "2", "3"]], draw = CONNECTION,
    # Each branch's thread is screwed onto a port or takes a pipe's fitting.
    construction = ["1", "2", "3"],
    doc = "A three-way fitting: three branches on one connected volume, drawn as the lines meeting.")
