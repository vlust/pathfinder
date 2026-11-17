"""Field harness W-FIELD-1: three plugs at the cabinet, three cables to JB-1.

Two Belden 9842 pair cables and a generic actuator cable leave the cabinet on
three Phoenix COMBICON plugs, run together in one trunk, and end in flying
leads at JB-1. Each Belden screen is bonded at the cabinet end only, by a
drain lead to a PE block of its own in CAB-1.

Cut lengths include spare; the run lengths are on the formboard beside this
sheet.
"""
load("@pf/terminations.star", "Bare", "Ferrule", "land", "terminate")
load("@hardware/phoenix.star", "MSTB4")
load("@hardware/cables.star", "Belden9842", "hookup_wire")
load("@hardware/showcase-cables.star", "ActuatorCable")
load("@hardware/electrical.star", "Heatshrink")
load("@hardware/ferrules.star", "FERRULE_05")
load("//lib/interfaces.star", "Field", "Four")

analog = io("analog", Four)
actuators = io("actuators", Four)
auxiliary = io("auxiliary", Four)
analog_screen = io("analog_screen", Net)
auxiliary_screen = io("auxiliary_screen", Net)
jb = io("jb", Field)

Presentation(kind = "field harness", lens = "electrical")

# --- Cabinet end: the plugs --------------------------------------------------
x1 = MSTB4("X1", face1 = analog.c1, face2 = analog.c2, face3 = analog.c3, face4 = analog.c4,
    purpose = "to CAB-1 X10")
x2 = MSTB4("X2", face1 = actuators.c1, face2 = actuators.c2, face3 = actuators.c3, face4 = actuators.c4,
    purpose = "to CAB-1 X11")
x3 = MSTB4("X3", face1 = auxiliary.c1, face2 = auxiliary.c2, face3 = auxiliary.c3, face4 = auxiliary.c4,
    purpose = "to CAB-1 X12")

# --- The cables --------------------------------------------------------------
# A screen and its drain are one junction, so a Belden cable exposes it once,
# as aS; only the cabinet end is landed.
w1_screen = Net("W1-SCREEN")
w3_screen = Net("W3-SCREEN")
Belden9842("W1", length = mm(5500),
    a1 = x1.back1, a2 = x1.back2, a3 = x1.back3, a4 = x1.back4,
    b1 = jb.rtd1_p, b2 = jb.rtd1_n, b3 = jb.loop_p, b4 = jb.loop_n, aS = w1_screen)
ActuatorCable("W2", length = mm(5500), pins = {
    "A.1": x2.back1, "A.2": x2.back2, "A.3": x2.back3, "A.4": x2.back4,
    "B.1": jb.fill_out, "B.2": jb.fill_ret, "B.3": jb.vent_out, "B.4": jb.vent_ret,
})
Belden9842("W3", length = mm(5500),
    a1 = x3.back1, a2 = x3.back2, a3 = x3.back3, a4 = x3.back4,
    b1 = jb.rtd2_p, b2 = jb.rtd2_n, b3 = jb.switch_feed, b4 = jb.switch_sig, aS = w3_screen)

DrainWire = hookup_wire("GNYE")
DrainWire("W-D1", a = w1_screen, b = analog_screen, length = mm(200))
DrainWire("W-D3", a = w3_screen, b = auxiliary_screen, length = mm(200))

Heatshrink("H1", length = mm(80), diameter = mm(12))

# --- How the ends are finished -----------------------------------------------
# The Belden cores are stranded 24 AWG, which the plugs and the 1 mm² blocks
# at JB-1 both take bare. The actuator cable's 0.5 mm² cores take a ferrule.
# The drain leads land bare: the ground blocks take a ferrule only from 1 mm².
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
terminate(Bare(on = [analog_screen, auxiliary_screen]))

Harness(name = "W-FIELD-1")
