"""The parts of a purge bench, as generic types: what each one is, its
ports and how it is drawn. No datasheet stands behind them yet: a bought
part from a maker's library takes each one's place as it is chosen.
"""
load("@pf/components.star", "Attribute", "ComponentType")
load("@pf/generics.star", "BATTERY", "INDICATOR_LIGHT", "PUSH_BUTTON", "SOLENOID_VALVE", "VALVE", "VESSEL")
load("@pf/symbols.star", "Battery", "Coil", "HandValve", "Lamp", "PushButton", "Regulator",
     "SolenoidValve", "Supply", "Vent")

GasBottle = ComponentType("parts.GasBottle", parent = VESSEL, kind = "gas-bottle", ports = ["port"],
    attributes = {"pressure": Attribute(bar, required = True, doc = "the pressure it is filled to")},
    symbol = Supply,
    doc = "A bottle of pressurised gas with its outlet valve: where the bench's gas comes from.")

PressureRegulator = ComponentType("parts.PressureRegulator", parent = VALVE, kind = "pressure-regulator",
    ports = ["inlet", "outlet"],
    attributes = {"outlet_pressure": Attribute(bar, required = True, doc = "the pressure it holds behind it")},
    symbol = Regulator,
    doc = """Self-operated pressure regulator. Its inlet and outlet are two
    nodes: the pressure behind it is not the pressure in front of it.""")

HandValve = ComponentType("parts.HandValve", parent = VALVE, kind = "hand-valve", ports = ["a", "b"],
    symbol = HandValve,
    doc = "A two-port valve an operator opens; the seat joins nothing in the design.")

SolenoidValve = ComponentType("parts.SolenoidValve", parent = SOLENOID_VALVE,
    pins = {"A1": "A1", "A2": "A2"}, ports = ["a", "b"],
    part = Part(normally = "closed"),
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    doc = """Normally closed solenoid valve, energised to open. Ports a and b
    are the gas line, A1 and A2 the coil; the two never join.""")

Vent = ComponentType("parts.Vent", ports = ["port"], symbol = Vent,
    doc = "Where the purge gas leaves the bench, to atmosphere.")

Battery = ComponentType("parts.Battery", parent = BATTERY, pins = {"p": "p", "n": "n"},
    attributes = {"voltage": Attribute(V, required = True, doc = "its nominal voltage")},
    symbol = Battery,
    doc = "A battery that powers the bench's control circuit.")

PushButton = ComponentType("parts.PushButton", parent = PUSH_BUTTON, pins = {"a": "a", "b": "b"},
    symbol = PushButton,
    doc = "A momentary push button with one normally open contact.")

Lamp = ComponentType("parts.Lamp", parent = INDICATOR_LIGHT, pins = {"a": "a", "b": "b"},
    symbol = Lamp,
    doc = "An indicator light, lit while the purge valve is driven.")
