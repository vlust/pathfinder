"""How W-VEH-1 is built: its cables and wires, their labels, and the
sections they run in.

A wire's colour says what it carries: supply positive red, return blue, a
switched 24 V output orange, the present loop yellow, the ground lead green.
End a is at the tank or the battery, end b at the avionics. Each takes the
length its route along the sections below gives it; W1 states one, and is
checked against its route."""
load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_20_2", "M22759_16_20_3",
    "M22759_16_20_4", "M22759_16_20_6", "M22759_16_22_5", "M27500_22SB2T23")
load("@pf/harness.star", "Breakout", "Labels", "Section")
load("@hardware/sleeving.star", "PTN0_25", "PTN0_50")
load("@hardware/markers.star", "TMS_SCE_1_4", "TMS_SCE_1_8")

def screened(name, at, b1, b2, length = None):
    """A screened pair from a device plug's back and backshell, `at`, to
    cavities `b1` and `b2` of an avionics plug; its screen is cut back
    there."""
    w = M27500_22SB2T23(name, length = length,
        a1 = at.back1, a2 = at.back2, aS = at.screen, b1 = b1, b2 = b2)
    NotConnected(w.bS)
    return w

# --- LOX tank ----------------------------------------------------------------------
screened("W1", p4, p1.backA, p1.backB, length = mm(2600))
screened("W2", p5, p1.backC, p1.backD)
M22759_16_20_3("W3", p6.backA, p1.backE)
M22759_16_20_6("W4", p6.backB, sp1.b)
M22759_16_20_3("W5", p7.backA, p1.backF)
M22759_16_20_6("W6", p7.backB, sp1.c)
M22759_16_20_6("W7", sp1.a, p1.backG)

# --- LCH4 tank ---------------------------------------------------------------------
screened("W11", p8, p2.backA, p2.backB)
screened("W12", p9, p2.backC, p2.backD)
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
M27500_22SB2T23("W27", a1 = j_umb.backA, b1 = p3.backE, a2 = j_umb.backB, b2 = p3.backF,
    aS = sp3.a, bS = p3.backG)
M22759_16_20_4("W28", j_umb.backE, j_umb.backF, length = mm(150))

# --- The lead that leaves the harness -------------------------------------------
# The RS-485 screen's ground lead, from its splice at the umbilical plate;
# it lands outside, on the structure's ground stud.
w29 = M22759_16_22_5("W29", sp3.b)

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

# The plugs mate with the devices and the boxes, the plate with the
# umbilical; the ground lead lands on the structure.
bind(lox, p1)
bind(ch4, p2)
bind(power, p3)
bind(pt101, p4)
bind(pt101_shell, p4)
bind(tt101, p5)
bind(tt101_shell, p5)
bind(fv101, p6)
bind(vv102, p7)
bind(pt201, p8)
bind(pt201_shell, p8)
bind(tt201, p9)
bind(tt201_shell, p9)
bind(fv201, p10)
bind(vv202, p11)
bind(battery, p12)
bind(umbilical, j_umb)
bind(structure, w29)
Harness(name = "W-VEH-1")
