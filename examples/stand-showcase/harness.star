"""Three plugs, a trunk and three flying-lead branches into JB-1.

Belden cable screens are bonded at the cabinet end only. The actuator cable
is a generic 4 x 0.5 mm2 specification. Cut lengths include spare material;
route dimensions are authored separately and are not inferred allowances.
"""
load("//lib/interfaces.star", "Field", "Four", "CONTACTS")
load("@hardware/cables.star", "Belden9842", "hookup_wire")
load("@hardware/electrical.star", "EarthStud", "Heatshrink")
load("@hardware/showcase-cables.star", "ActuatorCable")
load("@pf/routing.star", "place", "branch", "section")
analog = io("analog", Four)
actuators = io("actuators", Four)
auxiliary = io("auxiliary", Four)
jb = io("jb", Field)
pe = io("pe", Net)
longer = config("longer", bool, default = False)
Connector = Module("@hardware/Phoenix4.star")
a = Four("a")
v = Four("v")
u = Four("u")

Connector(name = "X1", ITF = Four, face = analog, back = a, gender = "female", pinout = CONTACTS)
Connector(name = "X2", ITF = Four, face = actuators, back = v, gender = "female", pinout = CONTACTS)
Connector(name = "X3", ITF = Four, face = auxiliary, back = u, gender = "female", pinout = CONTACTS)
EarthStud("SHIELD-BOND", PE = pe)
w1 = Belden9842("W1", length = mm(6500 if longer else 5500),
    a1 = a.c1, a2 = a.c2, a3 = a.c3, a4 = a.c4,
    b1 = jb.rtd1_p, b2 = jb.rtd1_n, b3 = jb.loop_p, b4 = jb.loop_n, aD = Net("screen1"))
w3 = Belden9842("W3", length = mm(5500),
    a1 = u.c1, a2 = u.c2, a3 = u.c3, a4 = u.c4,
    b1 = jb.rtd2_p, b2 = jb.rtd2_n, b3 = jb.switch_feed, b4 = jb.switch_sig, aD = Net("screen3"))
DrainWire = hookup_wire("GNYE")
DrainWire("W-D1", a = w1.aD, b = pe, length = mm(200))
DrainWire("W-D3", a = w3.aD, b = pe, length = mm(200))
ActuatorCable("W2", length = mm(5500), pins = {
    "A.1": v.c1, "A.2": v.c2, "A.3": v.c3, "A.4": v.c4,
    "B.1": jb.fill_out, "B.2": jb.fill_ret, "B.3": jb.vent_out, "B.4": jb.vent_ret,
})
# Flying leads are exposed directly: ferrule selection for the AWG24 cable
# is intentionally left open, without converting AWG to a guessed metric size.
Heatshrink("H1", length = mm(80), diameter = mm(12))
Harness(name = "W-FIELD-1")
View(lens = "electrical")
expose("analog", at = "X1.face")
expose("actuators", at = "X2.face")
expose("auxiliary", at = "X3.face")
endpoint("jb", kind = "leads", contacts = {
    "W1.1": "W1:B.1", "W1.2": "W1:B.2", "W1.3": "W1:B.3", "W1.4": "W1:B.4",
    "W2.1": "W2:B.1", "W2.2": "W2:B.2", "W2.3": "W2:B.3", "W2.4": "W2:B.4",
    "W3.1": "W3:B.1", "W3.2": "W3:B.2", "W3.3": "W3:B.3", "W3.4": "W3:B.4",
})
expose("jb", at = "jb")

Layout(placements = {
    "X1": place(at = (0, 40)), "X2": place(at = (0, 160)),
    "X3": place(at = (0, 280)), "W1": place(at = (900, 40)),
    "W2": place(at = (900, 160)), "W3": place(at = (900, 280)),
    "SHIELD-BOND": place(at = (0, 400)), "H1": place(at = (430, 240)),
}, branches = {
    "B1": branch(at = (240, 160), label = "Cabinet fan-in"),
    "B2": branch(at = (660, 160), label = "JB fan-out"),
}, sections = {
    "S1": section("X1", "B1", length = mm(400), carries = ["W1"]),
    "S2": section("X2", "B1", length = mm(400), carries = ["W2"]),
    "S3": section("X3", "B1", length = mm(400), carries = ["W3"]),
    "TRUNK": section("B1", "B2", length = mm(4200), carries = ["W1", "W2", "W3"]),
    "S4": section("B2", "W1", length = mm(400), carries = ["W1"], label = "Analog leads"),
    "S5": section("B2", "W2", length = mm(400), carries = ["W2"], label = "Valve leads"),
    "S6": section("B2", "W3", length = mm(400), carries = ["W3"], label = "Auxiliary leads"),
}, source = "Authored flattened harness layout; cable placements denote flying-lead ends, not separate hardware")
