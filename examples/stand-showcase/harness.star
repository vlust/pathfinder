"""Three plugs, a trunk and three flying-lead branches into JB-1.

Belden cable screens are bonded at the cabinet end only. The actuator cable
is a generic 4 x 0.5 mm2 specification. Cut lengths include spare material;
route dimensions are authored separately and are not inferred allowances.
"""
load("//lib/interfaces.star", "Field", "Four", "CONTACTS")
load("@hardware/cables.star", "Belden9842", "hookup_wire")
load("@hardware/electrical.star", "EarthStud", "Heatshrink")
load("@hardware/showcase-cables.star", "ActuatorCable")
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

X1 = Connector(name = "X1", ITF = Four, face = analog, back = a, gender = "female", pinout = CONTACTS)
X2 = Connector(name = "X2", ITF = Four, face = actuators, back = v, gender = "female", pinout = CONTACTS)
X3 = Connector(name = "X3", ITF = Four, face = auxiliary, back = u, gender = "female", pinout = CONTACTS)
EarthStud("SHIELD-BOND", PE = pe)
# A screen end and its drain wire are one junction, so a cable exposes it
# once, as aS. Each is landed at the cabinet end only, through a short lead
# to the bond stud.
screen1 = Net()
screen3 = Net()
w1 = Belden9842("W1", length = mm(6500 if longer else 5500),
    a1 = a.c1, a2 = a.c2, a3 = a.c3, a4 = a.c4,
    b1 = jb.rtd1_p, b2 = jb.rtd1_n, b3 = jb.loop_p, b4 = jb.loop_n, aS = screen1)
w3 = Belden9842("W3", length = mm(5500),
    a1 = u.c1, a2 = u.c2, a3 = u.c3, a4 = u.c4,
    b1 = jb.rtd2_p, b2 = jb.rtd2_n, b3 = jb.switch_feed, b4 = jb.switch_sig, aS = screen3)
DrainWire = hookup_wire("GNYE")
DrainWire("W-D1", a = screen1, b = pe, length = mm(200))
DrainWire("W-D3", a = screen3, b = pe, length = mm(200))
w2 = ActuatorCable("W2", length = mm(5500), pins = {
    "A.1": v.c1, "A.2": v.c2, "A.3": v.c3, "A.4": v.c4,
    "B.1": jb.fill_out, "B.2": jb.fill_ret, "B.3": jb.vent_out, "B.4": jb.vent_ret,
})
# Flying leads are exposed directly: ferrule selection for the AWG24 cable
# is intentionally left open, without converting AWG to a guessed metric size.
Heatshrink("H1", length = mm(80), diameter = mm(12))
Harness(name = "W-FIELD-1")
Presentation(lens = "electrical")
