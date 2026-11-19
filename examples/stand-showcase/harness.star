"""Field harness W-FIELD-1: three plugs at the cabinet, three cables to JB-1.

Two Belden 9842 pair cables and a generic actuator cable leave the cabinet on
three Phoenix COMBICON plugs, run together in one trunk, and end in flying
leads at JB-1. The two Belden screens are earthed at the cabinet end in the two
ways a screen can be, on purpose, to show both: W1's drain lands straight on
CAB-1's earth stud in a ring lug; W3's drain is crimped to a green-yellow lead
in a splice, and the lead lands on a PE block of its own. At JB-1, W1's screen
is cut back; W3's lands on JB-1's earth stud too, so W3's screen is earthed at
both ends. That is done to show it can be: a screen earthed at both ends
carries any current between the two earths.

Cut lengths include spare; the run lengths are on the formboard beside this
sheet.
"""
load("@pf/colours.star", "GNYE")
load("@hardware/phoenix.star", "MSTB4")
load("@hardware/cables.star", "Belden9842", "hookup_wire")
load("@hardware/showcase-cables.star", "ActuatorCable")
load("@hardware/electrical.star", "CrimpSplice", "Heatshrink")
load("//lib/interfaces.star", "Field", "Four")

analog = io(Four)
actuators = io(Four)
auxiliary = io(Four)

Presentation(kind = "field harness", lens = ELECTRICAL)

# --- The cables --------------------------------------------------------------
# A screen and its drain are one conductor end, so a Belden cable gives each
# screen end once, as aS and bS. The drain lead is a conductor of its own.
w1 = Belden9842("W1", length = mm(5500))
w2 = ActuatorCable("W2", length = mm(5500))
w3 = Belden9842("W3", length = mm(5500))
DrainWire = hookup_wire(GNYE)
drain = DrainWire("W-D3", length = mm(200))

# --- Cabinet end: the plugs --------------------------------------------------
# What each plug mates with is derived from the nets its face is on. Each
# end is passed plain, and the plug finishes it as its type states: the
# Belden conductors are stranded 24 AWG, which no ferrule is for, so they go
# in bare; the actuator cable's fine 0.5 mm² conductors take a ferrule.
x1 = MSTB4("X1", face1 = analog.c1, face2 = analog.c2, face3 = analog.c3, face4 = analog.c4,
    back1 = w1.a1, back2 = w1.a2, back3 = w1.a3, back4 = w1.a4)
x2 = MSTB4("X2", face1 = actuators.c1, face2 = actuators.c2, face3 = actuators.c3, face4 = actuators.c4,
    back1 = w2.a1, back2 = w2.a2, back3 = w2.a3, back4 = w2.a4)
x3 = MSTB4("X3", face1 = auxiliary.c1, face2 = auxiliary.c2, face3 = auxiliary.c3, face4 = auxiliary.c4,
    back1 = w3.a1, back2 = w3.a2, back3 = w3.a3, back4 = w3.a4)

# W3's drain is crimped to the lead in a splice: each end on a port of its
# own, joined by the barrel, which the splice crimps onto it.
sp3 = CrimpSplice("SP3", a = w3.aS, b = drain, purpose = "W3 drain to its lead")

Heatshrink("H1", length = mm(80), diameter = mm(12))

# --- JB-1 end: flying leads --------------------------------------------------
# Each lead leaves the harness on the net the plant gives its field, and the
# 1 mm² block it lands on at JB-1 finishes it: the Belden conductors bare,
# the actuator cable's in a ferrule.
jb = io(Field(
    rtd1_p = w1.b1,
    rtd1_n = w1.b2,
    loop_p = w1.b3,
    loop_n = w1.b4,
    fill_out = w2.b1,
    fill_ret = w2.b2,
    vent_out = w2.b3,
    vent_ret = w2.b4,
    rtd2_p = w3.b1,
    rtd2_n = w3.b2,
    switch_feed = w3.b3,
    switch_sig = w3.b4,
))

# --- The screens -------------------------------------------------------------
# W1's drain goes onto CAB-1's earth stud, which takes it in a ring lug, and
# is cut back at JB-1. W3's drain lead lands on a PE block at CAB-1, which
# takes it bare: the ground blocks take a ferrule only from 1 mm². W3's drain
# lands on JB-1's earth stud in a ring lug.
analog_screen = io(w1.aS)
auxiliary_screen = io(drain)
jb_earth = io(w3.bS)
# W1's screen is cut back at JB-1, on purpose: no ground loop through it.
NotConnected(w1.bS)

Harness(name = "W-FIELD-1")
