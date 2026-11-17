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
load("@pf/terminations.star", "Bare", "Ferrule", "Lug", "land", "terminate")
load("@hardware/phoenix.star", "MSTB4")
load("@hardware/cables.star", "Belden9842", "hookup_wire")
load("@hardware/showcase-cables.star", "ActuatorCable")
load("@hardware/electrical.star", "CrimpSplice", "Heatshrink")
load("@hardware/ferrules.star", "FERRULE_05")
load("//lib/interfaces.star", "Field", "Four")

# A generic M5 ring lug for 0.1 to 0.5 mm², like the field instruments: which
# product it is, is a later step.
RING_LUG = Part(kind = "ring-lug", spec = "M5, 0.1-0.5 mm2")

analog = io("analog", Four)
actuators = io("actuators", Four)
auxiliary = io("auxiliary", Four)
analog_screen = io("analog_screen", Net)
auxiliary_screen = io("auxiliary_screen", Net)
jb_earth = io("jb_earth", Net)
jb = io("jb", Field)

Presentation(kind = "field harness", lens = "electrical")

# --- Cabinet end: the plugs --------------------------------------------------
# What each plug mates with is derived from the nets its face is on.
x1 = MSTB4("X1", face1 = analog.c1, face2 = analog.c2, face3 = analog.c3, face4 = analog.c4)
x2 = MSTB4("X2", face1 = actuators.c1, face2 = actuators.c2, face3 = actuators.c3, face4 = actuators.c4)
x3 = MSTB4("X3", face1 = auxiliary.c1, face2 = auxiliary.c2, face3 = auxiliary.c3, face4 = auxiliary.c4)

# --- The cables --------------------------------------------------------------
# A screen and its drain are one conductor end, so a Belden cable exposes each
# end once, as aS and bS. The two Belden cables are earthed differently on
# purpose, to show both ways: W1's drain lands straight on the cabinet's earth
# stud; W3's is spliced to a lead, which lands on a PE block of its own.
# W1 is earthed at the cabinet end only and cut back at JB-1 (bS left free),
# so no ground loop runs through its screen.
#
# W3's screen is earthed at both ends, done to show it can be: the harness
# states the screen's net, SP3 and both screen ends are on it, and it leaves
# the harness at two doors, auxiliary_screen to CAB-1 and jb_earth to JB-1.
w3_screen = Net("w3_screen")
sp3 = CrimpSplice("SP3", p = w3_screen, purpose = "W3 drain to its lead")
Belden9842("W1", length = mm(5500),
    a1 = x1.back1, a2 = x1.back2, a3 = x1.back3, a4 = x1.back4,
    b1 = jb.rtd1_p, b2 = jb.rtd1_n, b3 = jb.loop_p, b4 = jb.loop_n, aS = analog_screen)
ActuatorCable("W2", length = mm(5500), ends = {
    "A.1": x2.back1, "A.2": x2.back2, "A.3": x2.back3, "A.4": x2.back4,
    "B.1": jb.fill_out, "B.2": jb.fill_ret, "B.3": jb.vent_out, "B.4": jb.vent_ret,
})
Belden9842("W3", length = mm(5500),
    a1 = x3.back1, a2 = x3.back2, a3 = x3.back3, a4 = x3.back4,
    b1 = jb.rtd2_p, b2 = jb.rtd2_n, b3 = jb.switch_feed, b4 = jb.switch_sig, aS = sp3.p, bS = jb_earth)

DrainWire = hookup_wire("GNYE")
DrainWire("W-D3", a = sp3.p, b = auxiliary_screen, length = mm(200))

Heatshrink("H1", length = mm(80), diameter = mm(12))

# --- How the ends are finished -----------------------------------------------
# The Belden cores are stranded 24 AWG, which the plugs and the 1 mm² blocks
# at JB-1 both take bare. The actuator cable's 0.5 mm² cores take a ferrule.
# W1's drain goes onto the earth stud in a ring lug, and so does W3's at
# JB-1. W3's drain lead lands bare: the ground blocks take a ferrule only from
# 1 mm².
land(x1.back1, Bare())
land(x1.back2, Bare())
land(x1.back3, Bare())
land(x1.back4, Bare())
land(x3.back1, Bare())
land(x3.back2, Bare())
land(x3.back3, Bare())
land(x3.back4, Bare())
terminate(Bare(on = [jb.rtd1_p, jb.rtd1_n, jb.loop_p, jb.loop_n,
                     jb.rtd2_p, jb.rtd2_n, jb.switch_feed, jb.switch_sig]))
land(x2.back1, Ferrule(FERRULE_05))
land(x2.back2, Ferrule(FERRULE_05))
land(x2.back3, Ferrule(FERRULE_05))
land(x2.back4, Ferrule(FERRULE_05))
terminate(Ferrule(FERRULE_05, on = [jb.fill_out, jb.fill_ret, jb.vent_out, jb.vent_ret]))
terminate(Lug(RING_LUG, on = analog_screen))
terminate(Bare(on = auxiliary_screen))
terminate(Lug(RING_LUG, on = jb_earth))

Harness(name = "W-FIELD-1")
