"""Field junction box JB-1: one terminal block for every circuit of the field harness.

Each circuit arrives from the harness on point 1 of its block and leaves to
its instrument on point 2. The blocks are WAGO's 1 mm² size, the one that
takes the harness's 24 AWG conductors.

    Rail 1  X2.1 … X2.12
"""
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@hardware/wago.star", "TopJobS_2000_1201")
load("@hardware/mechanical.star", "JunctionEnclosure")
load("@hardware/electrical.star", "EarthStud")
load("//lib/interfaces.star", "DigitalIn24V", "DigitalOut24V", "Field", "Loop420", "Rtd2Wire")
load("//lib/policies.star", "Layout")

field = io("field", Field)
temperature = io("temperature", Rtd2Wire)
temperature2 = io("temperature2", Rtd2Wire)
pressure = io("pressure", Loop420)
fill = io("fill", DigitalOut24V)
vent = io("vent", DigitalOut24V)
position = io("position", DigitalIn24V)
earth = io("earth", Net)

Presentation(kind = "junction box", lens = "electrical")

# --- Rail 1: terminal strip X2 -----------------------------------------------
x2_1 = TopJobS_2000_1201("X2.1", p1 = field.rtd1_p, p2 = temperature.p, purpose = "TT-101 +")
x2_2 = TopJobS_2000_1201("X2.2", p1 = field.rtd1_n, p2 = temperature.n, purpose = "TT-101 −")
x2_3 = TopJobS_2000_1201("X2.3", p1 = field.loop_p, p2 = pressure.p, purpose = "PT-101 loop supply")
x2_4 = TopJobS_2000_1201("X2.4", p1 = field.loop_n, p2 = pressure.n, purpose = "PT-101 loop return")
x2_5 = TopJobS_2000_1201("X2.5", p1 = field.fill_out, p2 = fill.out, purpose = "FV-201 coil")
x2_6 = TopJobS_2000_1201("X2.6", p1 = field.fill_ret, p2 = fill.ret, purpose = "FV-201 coil return")
x2_7 = TopJobS_2000_1201("X2.7", p1 = field.vent_out, p2 = vent.out, purpose = "VV-202 coil")
x2_8 = TopJobS_2000_1201("X2.8", p1 = field.vent_ret, p2 = vent.ret, purpose = "VV-202 coil return")
x2_9 = TopJobS_2000_1201("X2.9", p1 = field.rtd2_p, p2 = temperature2.p, purpose = "spare RTD +")
x2_10 = TopJobS_2000_1201("X2.10", p1 = field.rtd2_n, p2 = temperature2.n, purpose = "spare RTD −")
x2_11 = TopJobS_2000_1201("X2.11", p1 = field.switch_feed, p2 = position.feed, purpose = "ZS-201 feed")
x2_12 = TopJobS_2000_1201("X2.12", p1 = field.switch_sig, p2 = position.sig, purpose = "ZS-201 signal")

# W3's screen lands here in a ring lug, so it is earthed at both ends: the
# harness does that to show it can be.
EarthStud("PE1", PE = earth, purpose = "W3 screen earth")

JunctionEnclosure("ENCLOSURE")

# --- Where everything goes ---------------------------------------------------
Panel(
    Rail(
        Row(x2_1, x2_2, x2_3, x2_4, x2_5, x2_6, x2_7, x2_8, x2_9, x2_10, x2_11, x2_12),
    ),
    plate = (mm(300), mm(200)))

Cabinet(name = "JB-1", layout = Layout)
