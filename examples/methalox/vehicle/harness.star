"""Vehicle harness W-VEH-1: every electrical connection on the vehicle.

Thirteen D38999 connectors: a plug for each of the eight tank devices, a
plug for each of the avionics box's three receptacles and for the battery
box, and the jam nut receptacle on the umbilical plate. Each pressure and
temperature circuit is a screened pair whose screen is terminated in the
device plug's backshell and so on the device's body, and cut back at the
avionics: earthed at one end. The two valves of a tank return on one
conductor, joined in a splice near the tank.

    Avionics J1 (LOX)  P1  ──┬── P4 PT-101, P5 TT-101, P6 FV-101, P7 VV-102
    Avionics J2 (LCH4) P2  ──┼── P8 PT-201, P9 TT-201, P10 FV-201, P11 VV-202
    Avionics J3 (power) P3 ──┴── P12 battery box, J-UMB umbilical plate

Every contact is the standard contact its cavity brings; a sheet passes the
conductor. A spare cavity is passed NotConnected() and takes its contact
and a sealing plug.
"""
load("@hardware/d38999.star", "D38999", "PLUG", "JAM_NUT", "SOCKETS", "PINS", "KEY_N", "KEY_A", "KEY_B",
     "A_9_35", "A_9_98", "A_13_98", "A_15_97", "M85049_69_09N")
load("@hardware/milspec.star", "M22759_16_16", "M22759_16_20", "M27500_22SB2T23", "M81824_1_1_Y")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("//lib/interfaces.star", "BatteryAtBox", "PowerAtBox", "TankAtBox", "Umbilical")

# --- What the harness meets ------------------------------------------------------
# Each device's circuit and shell as the device's own receptacle has them,
# and each box's receptacle as the box has it.
pt101 = io(Loop420)
pt101_shell = io(Net)
tt101 = io(Rtd2Wire)
tt101_shell = io(Net)
fv101 = io(DigitalOut24V)
vv102 = io(DigitalOut24V)
pt201 = io(Loop420)
pt201_shell = io(Net)
tt201 = io(Rtd2Wire)
tt201_shell = io(Net)
fv201 = io(DigitalOut24V)
vv202 = io(DigitalOut24V)
lox = io(TankAtBox)
ch4 = io(TankAtBox)
power = io(PowerAtBox)
battery = io(BatteryAtBox)
umbilical = io(Umbilical)

Presentation(kind = "vehicle harness", lens = ELECTRICAL)

# --- The cables and wires ------------------------------------------------------
# End a is at the tank or the battery, end b at the avionics.
w1 = M27500_22SB2T23("W1", length = mm(2600))
w2 = M27500_22SB2T23("W2", length = mm(2600))
w3 = M22759_16_20("W3", length = mm(2500))
w4 = M22759_16_20("W4", length = mm(350))
w5 = M22759_16_20("W5", length = mm(2700))
w6 = M22759_16_20("W6", length = mm(450))
w7 = M22759_16_20("W7", length = mm(2300))
w11 = M27500_22SB2T23("W11", length = mm(4100))
w12 = M27500_22SB2T23("W12", length = mm(4100))
w13 = M22759_16_20("W13", length = mm(4000))
w14 = M22759_16_20("W14", length = mm(350))
w15 = M22759_16_20("W15", length = mm(4200))
w16 = M22759_16_20("W16", length = mm(450))
w17 = M22759_16_20("W17", length = mm(3800))
# The bus and the contactor coil, battery box to avionics; the charge
# current, umbilical plate to battery box; the RS-485 link, umbilical plate
# to avionics; and the loop that tells the station the umbilical is mated,
# a jumper in the plate's receptacle.
w21 = M22759_16_20("W21", length = mm(1900))
w22 = M22759_16_20("W22", length = mm(1900))
w23 = M22759_16_16("W23", length = mm(900))
w24 = M22759_16_16("W24", length = mm(900))
w25 = M22759_16_20("W25", length = mm(1900))
w26 = M22759_16_20("W26", length = mm(1900))
w27 = M27500_22SB2T23("W27", length = mm(2400))
w28 = M22759_16_20("W28", length = mm(150))

# --- LOX tank ----------------------------------------------------------------------
p4 = D38999("P4", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_09N,
    face1 = pt101.p, face2 = pt101.n, shell = pt101_shell,
    back1 = w1.a1, back2 = w1.a2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w1.aS, purpose = "PT-101 LOX tank pressure")
p5 = D38999("P5", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_A, backshell = M85049_69_09N,
    face1 = tt101.p, face2 = tt101.n, shell = tt101_shell,
    back1 = w2.a1, back2 = w2.a2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w2.aS, purpose = "TT-101 LOX tank temperature")
p6 = D38999("P6", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = fv101.out, faceB = fv101.ret, backA = w3, backB = w4, backC = NotConnected(),
    purpose = "FV-101 LOX fill valve")
p7 = D38999("P7", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = vv102.out, faceB = vv102.ret, backA = w5, backB = w6, backC = NotConnected(),
    purpose = "VV-102 LOX vent valve")
# The two valve returns enter side B of the splice, the one to the avionics
# leaves side A.
sp1 = M81824_1_1_Y("SP1", b = w4, c = w6, a = w7, purpose = "LOX valve returns")

# --- LCH4 tank ---------------------------------------------------------------------
p8 = D38999("P8", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_09N,
    face1 = pt201.p, face2 = pt201.n, shell = pt201_shell,
    back1 = w11.a1, back2 = w11.a2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w11.aS, purpose = "PT-201 LCH4 tank pressure")
p9 = D38999("P9", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_A, backshell = M85049_69_09N,
    face1 = tt201.p, face2 = tt201.n, shell = tt201_shell,
    back1 = w12.a1, back2 = w12.a2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w12.aS, purpose = "TT-201 LCH4 tank temperature")
p10 = D38999("P10", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = fv201.out, faceB = fv201.ret, backA = w13, backB = w14, backC = NotConnected(),
    purpose = "FV-201 LCH4 fill valve")
p11 = D38999("P11", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = vv202.out, faceB = vv202.ret, backA = w15, backB = w16, backC = NotConnected(),
    purpose = "VV-202 LCH4 vent valve")
sp2 = M81824_1_1_Y("SP2", b = w14, c = w16, a = w17, purpose = "LCH4 valve returns")

# --- Avionics box ------------------------------------------------------------------
# Each receptacle is keyed apart, so no plug fits the wrong one. The screens
# are cut back at this end.
p1 = D38999("P1", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_N,
    faceA = lox.p_p, faceB = lox.p_n, faceC = lox.t_p, faceD = lox.t_n, faceE = lox.fill_out,
    faceF = lox.vent_out, faceG = lox.valve_ret,
    backA = w1.b1, backB = w1.b2, backC = w2.b1, backD = w2.b2, backE = w3, backF = w5, backG = w7,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J1, LOX tank")
p2 = D38999("P2", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_A,
    faceA = ch4.p_p, faceB = ch4.p_n, faceC = ch4.t_p, faceD = ch4.t_n, faceE = ch4.fill_out,
    faceF = ch4.vent_out, faceG = ch4.valve_ret,
    backA = w11.b1, backB = w11.b2, backC = w12.b1, backD = w12.b2, backE = w13, backF = w15, backG = w17,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J2, LCH4 tank")
NotConnected(w1.bS)
NotConnected(w2.bS)
NotConnected(w11.bS)
NotConnected(w12.bS)
p3 = D38999("P3", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_B,
    faceA = power.bus_p, faceB = power.bus_n, faceC = power.coil_out, faceD = power.coil_ret,
    faceE = power.data_a, faceF = power.data_b, faceG = power.data_screen,
    backA = w21, backB = w22, backC = w25, backD = w26, backE = w27.b1, backF = w27.b2, backG = w27.bS,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J3, power and data")

# --- Battery box -------------------------------------------------------------------
# The charge current on size 16 contacts, at 16 AWG. The bus to the avionics
# is 20 AWG, as the avionics' size 20 cavities take it, so it is on size 20
# here too: a size 16 grommet does not seal on a 20 AWG wire.
p12 = D38999("P12", style = PLUG, arrangement = A_15_97, contacts = SOCKETS, key = KEY_N,
    faceD = battery.bus_p, faceE = battery.bus_n, faceL = battery.charge_p, faceM = battery.charge_n,
    faceA = battery.coil_out, faceB = battery.coil_ret,
    backD = w21, backE = w22, backL = w23, backM = w24, backA = w25, backB = w26,
    backC = NotConnected(), backF = NotConnected(), backG = NotConnected(), backH = NotConnected(),
    backJ = NotConnected(), backK = NotConnected(), purpose = "battery box J1")

# --- Umbilical plate ----------------------------------------------------------------
# A jam nut receptacle with pins: the umbilical's plug brings the sockets,
# since the station's side is the live one. The present loop is a jumper
# between E and F. The data screen is cut back here and earthed at the
# avionics.
j_umb = D38999("J-UMB", style = JAM_NUT, arrangement = A_15_97, contacts = PINS, key = KEY_N,
    faceC = umbilical.charge_p, faceG = umbilical.charge_n, faceA = umbilical.data_a, faceB = umbilical.data_b,
    faceE = umbilical.present_feed, faceF = umbilical.present_sig,
    backC = w23, backG = w24, backA = w27.a1, backB = w27.a2, backE = w28, backF = w28,
    backD = NotConnected(), backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(),
    backL = NotConnected(), backM = NotConnected(), purpose = "umbilical plate, charge and data")
NotConnected(w27.aS)

Harness(name = "W-VEH-1")
