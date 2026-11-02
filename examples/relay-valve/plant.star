"""An output card, an interface relay and a solenoid valve in a gas line.

Design 07: continuity that exists only in a state. Output 1 of the card K1
drives the coil of relay K12; K12's normally open contact switches +24 V onto
the coil of the fill valve FV-201; the gas line runs from the supply through
the hand valve HV-001, fitted normally closed, and FV-201 to the vessel.

Nothing here is always joined across the relay contact, the hand valve or the
fill valve: each is a net with a condition. A node is what is always joined.
What is joined in a state is derived, and the requirements below are checked
in the state they name.
"""
load("@pf/conditions.star", "Assume")
load("@hardware/electrical.star", "ControlSupply", "DigitalOutput", "Relay1CO")
load("@hardware/process.star", "GasSupply", "IsolationValve", "NormallyClosedSolenoid")

plus = Net("+24V")
zero = Net("0V")
ControlSupply("PS-1", p = plus, n = zero, purpose = "24 V DC control supply")

card = DigitalOutput("K1", purpose = "digital outputs")
k12 = Relay1CO("K12", A1 = card.out1, A2 = zero, c11 = plus, c14 = Net("fill_coil"),
    purpose = "fill valve interposing relay")
fv = NormallyClosedSolenoid("FV-201", tag = "FV-201", A1 = k12.c14, A2 = zero,
    a = Line("upstream"), b = Line("vessel"))

gn2 = GasSupply("GN2-SUPPLY", port = Line("supply"), pressure = bar(10))
# Fitted closed: the line stays isolated until someone opens it by hand.
hv = IsolationValve("HV-001", a = gn2.port, b = fv.a, open = False)

# As built nothing reaches the vessel or the valve coil.
require("isolated", at = [gn2.port, fv.b])
require("isolated", at = [plus, fv.A1])
# The relay closes the coil feed; the output reaches the relay, not the valve.
require("connected", at = [plus, fv.A1], assume = [Assume(k12, energised = True)])
require("isolated", at = [card.out1, fv.A1], assume = [Assume(k12, energised = True)])
# Gas reaches the vessel only with the hand valve open and the fill valve
# energised; with either shut, it does not.
require("connected", at = [gn2.port, fv.b],
    assume = [Assume(hv, open = True), Assume(fv, energised = True)])
require("isolated", at = [gn2.port, fv.b], assume = [Assume(fv, energised = True)])

Skid(name = "RELAY-VALVE")
