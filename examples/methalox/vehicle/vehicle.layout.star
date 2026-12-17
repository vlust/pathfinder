"""How the vehicle is built: each line's tube, and what the station
reaches of it: the fill couplings and the harness's umbilical plate."""
load("@hardware/process.star", "Tube")

load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_20_2", "M22759_16_20_3",
    "M22759_16_20_4", "M22759_16_20_6", "M22759_16_22_5")
load("@pf/harness.star", "Breakout", "Labels", "Section")
load("@hardware/sleeving.star", "PTN0_25", "PTN0_50")
load("@hardware/markers.star", "TMS_SCE_1_4", "TMS_SCE_1_8")

# --- Lines -----------------------------------------------------------------------------
Tube("L-101", qd101.vehicle, fv101_valve.valve.a, length = mm(600), pn = bar(40), dn = DN(10))
Tube("L-102", tk101.N1, fv101_valve.valve.b, length = mm(300), pn = bar(40), dn = DN(10))
Tube("L-103", tk101.N4, vv102_valve.valve.a, length = mm(200), pn = bar(40))
Tube("L-104", vv102_valve.valve.b, lox_vent.port, length = mm(400), pn = bar(40))
Tube("L-201", qd201.vehicle, fv201_valve.valve.a, length = mm(900), pn = bar(40), dn = DN(10))
Tube("L-202", tk201.N1, fv201_valve.valve.b, length = mm(300), pn = bar(40), dn = DN(10))
Tube("L-203", tk201.N4, vv202_valve.valve.a, length = mm(200), pn = bar(40))
Tube("L-204", vv202_valve.valve.b, lch4_vent.port, length = mm(400), pn = bar(40))

Place(oxygen.pressure.sensor, oxygen.temperature.sensor, fuel.pressure.sensor, fuel.temperature.sensor,
      fv101_valve.valve, vv102_valve.valve, fv201_valve.valve, vv202_valve.valve)

def vehicle_harness():
    """End a is at the tank or battery, end b at the avionics.
    The sections determine the wire lengths and check W1's stated cut.
    """
    p4, p5 = oxygen.pressure.plug, oxygen.temperature.plug
    p6, p7 = fv101_valve.plug, vv102_valve.plug
    p8, p9 = fuel.pressure.plug, fuel.temperature.plug
    p10, p11 = fv201_valve.plug, vv202_valve.plug
    Place(p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, j_umb, sp1, sp2, sp3)
    Place(oxygen.pressure.cable, oxygen.temperature.cable, fuel.pressure.cable, fuel.temperature.cable, data)

    # --- LOX tank ----------------------------------------------------------------------
    M22759_16_20_3("W3", p6.backA, p1.backE)
    M22759_16_20_6("W4", p6.backB, sp1.b)
    M22759_16_20_3("W5", p7.backA, p1.backF)
    M22759_16_20_6("W6", p7.backB, sp1.c)
    M22759_16_20_6("W7", sp1.a, p1.backG)

    # --- LCH4 tank ---------------------------------------------------------------------
    M22759_16_20_3("W13", p10.backA, p2.backE)
    M22759_16_20_6("W14", p10.backB, sp2.b)
    M22759_16_20_3("W15", p11.backA, p2.backF)
    M22759_16_20_6("W16", p11.backB, sp2.c)
    M22759_16_20_6("W17", sp2.a, p2.backG)

    # --- Power and data ------------------------------------------------------------------
    # The bus and the contactor coil, battery box to avionics; the charge
    # current, umbilical plate to battery box; the RS-485 link, umbilical plate
    # to avionics; and the loop that tells the station the umbilical is mated,
    # a jumper in the plate's receptacle. The data screen is earthed at the
    # avionics, and at the plate through its splice and ground lead.
    M22759_16_20_2("W21", p3.backA, p12.backD)
    M22759_16_20_6("W22", p3.backB, p12.backE)
    M22759_16_16_2("W23", p12.backL, j_umb.backC)
    M22759_16_16_6("W24", p12.backM, j_umb.backG)
    M22759_16_20_3("W25", p3.backC, p12.backA)
    M22759_16_20_6("W26", p3.backD, p12.backB)
    M22759_16_20_4("W28", j_umb.backE, j_umb.backF, length = mm(150))

    # --- The lead that leaves the harness -------------------------------------------
    # The RS-485 screen's ground lead, from its splice at the umbilical plate;
    # it lands outside, on the structure's ground stud.
    w29 = M22759_16_22_5("W29", sp3.b, ground.PE)

    # --- Labels: on every conductor end at a connector or a splice, and on
    # every cable end; their texts come from the designators.
    Labels(conductor = TMS_SCE_1_8, cable = TMS_SCE_1_4)

    # --- Where it runs --------------------------------------------------------------
    # From the avionics box, a trunk to each tank in turn and one aft to the
    # battery box and the umbilical plate. The trunks are sleeved, each in the
    # braid its bundle fits: the trunk to the LOX tank carries both tanks'
    # circuits, the others half or less.
    b1 = Breakout("B1")
    b2 = Breakout("B2")
    b3 = Breakout("B3")
    b4 = Breakout("B4")
    Section(p1, b1, mm(200))
    Section(p2, b1, mm(250))
    Section(p3, b1, mm(300))
    Section(b1, b2, mm(1800), cover = PTN0_50)
    Section(b2, p4, mm(300))
    Section(b2, p5, mm(300))
    Section(b2, sp1, mm(250))
    Section(sp1, p6, mm(200))
    Section(sp1, p7, mm(250))
    Section(b2, b3, mm(1500), cover = PTN0_25)
    Section(b3, p8, mm(300))
    Section(b3, p9, mm(300))
    Section(b3, sp2, mm(250))
    Section(sp2, p10, mm(200))
    Section(sp2, p11, mm(250))
    Section(b1, b4, mm(900), cover = PTN0_25)
    Section(b4, p12, mm(300))
    Section(b4, j_umb, mm(500))
    Section(j_umb, sp3, mm(80))
    Section(sp3, w29, mm(300))

    Harness(name = "W-VEH-1")

Location("W-VEH-1", vehicle_harness)
bind(fill, lox = qd101.umbilical, ch4 = qd201.umbilical)
bind(umbilical, j_umb.face)
System(name = "VEHICLE")
