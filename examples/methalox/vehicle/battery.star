"""Battery box BAT-1: two 12 V batteries in series, the contactor that puts
them on the bus, and the D38999 receptacle the harness plugs into.

The pack is 24 V nominal and charges to 28 V through the umbilical. The
contactor closes the pack onto the bus when the avionics energises its
coil; the charge current enters on the bus side of the contactor, so the
pack charges only with the contactor closed. Two copper studs, one for the
positive and one for the return, take the lugs that meet there.

    BT1 + ─ K1 ─ S1 ─┬─ J1.D bus +       BT1 − ── BT2 +
                     └─ J1.L charge +     BT2 − ─ S2 ─┬─ J1.E bus −
                                                      └─ J1.M charge −

The bus leaves on 20 AWG in size 20 cavities, as far as the avionics,
whose receptacle has no larger; the charge current on 16 AWG in size 16.
The vehicle's sheet draws the box open, so the pack is read there with the
harness that reaches it.
"""
load("@hardware/battery.star", "LEV200_24V", "PC925")
load("@hardware/d38999.star", "D38999", "WALL_MOUNT", "PINS", "KEY_N", "A_15_97")
load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_16_9", "M22759_16_20_2",
    "M22759_16_20_3", "M22759_16_20_6")
load("//lib/interfaces.star", "BatteryAtBox")
load("//lib/parts.star", "BusStud")

battery = io(BatteryAtBox)

Presentation(kind = "battery box", draw = FRAME)

# --- The conductors ----------------------------------------------------------------
# Coloured by what they carry, as the vehicle's harnesses are: the positive
# red, the return blue, the contactor's switched coil feed orange; the link
# between the two batteries, which is neither, white.
w1 = M22759_16_16_2("W1", length = mm(250))
w2 = M22759_16_16_2("W2", length = mm(150))
w3 = M22759_16_16_9("W3", length = mm(200))
w4 = M22759_16_16_6("W4", length = mm(300))
w5 = M22759_16_20_2("W5", length = mm(200))
w6 = M22759_16_16_2("W6", length = mm(200))
w7 = M22759_16_20_6("W7", length = mm(200))
w8 = M22759_16_16_6("W8", length = mm(200))
w9 = M22759_16_20_3("W9", length = mm(250))
w10 = M22759_16_20_6("W10", length = mm(250))

# --- The pack ----------------------------------------------------------------------
bt1 = PC925("BT1", p = w1, n = w3, purpose = "pack, upper battery")
bt2 = PC925("BT2", p = w3, n = w4, purpose = "pack, lower battery")
k1 = LEV200_24V("K1", main1 = w1, main2 = w2, x1 = w9, x2 = w10, purpose = "pack to bus")
s1 = BusStud("S1", p1 = w2, p2 = w5, p3 = w6, purpose = "bus +")
s2 = BusStud("S2", p1 = w4, p2 = w7, p3 = w8, purpose = "bus −")

# --- The wall ------------------------------------------------------------------------
j1 = D38999("J1", style = WALL_MOUNT, arrangement = A_15_97, contacts = PINS, key = KEY_N,
    faceD = battery.bus_p, faceE = battery.bus_n, faceL = battery.charge_p, faceM = battery.charge_n,
    faceA = battery.coil_out, faceB = battery.coil_ret,
    backD = w5, backL = w6, backE = w7, backM = w8, backA = w9, backB = w10,
    backC = NotConnected(), backF = NotConnected(), backG = NotConnected(), backH = NotConnected(),
    backJ = NotConnected(), backK = NotConnected(), purpose = "to the vehicle harness")
