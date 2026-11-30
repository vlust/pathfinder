"""Umbilical W-UMB-1: the station's charge current, data and present loop
to the vehicle.

A HEAVYCON sleeve housing with a male crimp insert at the station, a D38999
plug with sockets at the vehicle, which mates the vehicle's umbilical plate
receptacle. The conductors are M22759/16 wire: 16 AWG for the charge
current, 20 AWG for the RS-485 pair and the present loop, each taking the
HEAVYCON crimp contact of its size at the station and the D38999 contact
of its size at the vehicle. The two hoses beside it are the system's.
"""
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_HLFD", "HC_B10_I_CT_M")
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_N", "A_15_97")
load("@pf/harness.star", "Labels", "Section")
load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_20_4", "M22759_16_20_5",
    "M22759_16_20_7", "M22759_16_20_8")
load("@hardware/markers.star", "TMS_SCE_1_8")
load("//lib/interfaces.star", "Umbilical")

station = io(Umbilical)
vehicle = io(Umbilical)

Presentation(kind = "umbilical", lens = ELECTRICAL)

# Coloured by what each carries, as the vehicle harness is: the charge
# positive red, its return blue, RS-485 A violet and B grey, the present
# loop's feed yellow and its signal green.
w1 = M22759_16_16_2("W1")
w2 = M22759_16_16_6("W2")
w3 = M22759_16_20_7("W3")
w4 = M22759_16_20_8("W4")
w5 = M22759_16_20_4("W5")
w6 = M22759_16_20_5("W6")

# --- Station end ---------------------------------------------------------------------------
x1 = Heavycon("X1", housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M,
    face1 = station.charge_p, face2 = station.charge_n, face3 = station.data_a, face4 = station.data_b,
    face5 = station.present_feed, face6 = station.present_sig,
    back1 = w1, back2 = w2, back3 = w3, back4 = w4, back5 = w5, back6 = w6,
    back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(), back10 = NotConnected(),
    backPE = NotConnected(), purpose = "to CAB-1 X11")

# --- Vehicle end ---------------------------------------------------------------------------
p1 = D38999("P1", style = PLUG, arrangement = A_15_97, contacts = SOCKETS, key = KEY_N,
    faceC = vehicle.charge_p, faceG = vehicle.charge_n, faceA = vehicle.data_a, faceB = vehicle.data_b,
    faceE = vehicle.present_feed, faceF = vehicle.present_sig,
    backC = w1, backG = w2, backA = w3, backB = w4, backE = w5, backF = w6,
    backD = NotConnected(), backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(),
    backL = NotConnected(), backM = NotConnected(), purpose = "to the vehicle's umbilical plate")

# --- Labels: on every conductor end at a connector or a splice, and on
# every cable end; their texts come from the designators.
Labels(conductor = TMS_SCE_1_8)

# --- Where it runs: one section, station to vehicle -----------------------
Section(x1, p1, mm(8000))

Harness(name = "W-UMB-1")
