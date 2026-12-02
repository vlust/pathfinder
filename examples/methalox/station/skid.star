"""Fuelling skid SKID-1: the LOX and LCH4 supplies, their fill valves and
pressure transmitters, the EtherCAT box that drives the valves and the
status tower, and the junction box where the field harness and the
transmitters' cordsets end.

    LOX supply  ── FV-301 ── T-301 ── to the umbilical's LOX hose
                                └── PT-301
    LCH4 supply ── FV-302 ── T-302 ── to the umbilical's LCH4 hose
                                └── PT-302

The EtherCAT box A1 drives each valve's solenoid on a bought cordset, an
M12 plug moulded onto 5 m of cable whose free end lands in the valve's
terminal box, and the status tower on a cordset moulded at both ends. The
box's type states its M8 EtherCAT sockets X40 and X41 and its 7/8" power
connectors X60 and X61; neither connection is drawn, because the library
has no cordset for either and nothing models a data link yet (issue 49).
"""
load("@hardware/beckhoff.star", "EP2028_0032")
load("@hardware/buschjost.star", "A9128_0804_4242_F")
load("@hardware/druck.star", "UNIK5000F_PTX_G")
load("@hardware/phoenix.star", "PSD_S_50_CE_M12_5P", "SAC_3P_50_PUR_M12FS", "SAC_3P_50_PUR_M12FS_SOCKET",
     "SAC_3P_M12MS_50_PUR", "SAC_3P_M12MS_50_PUR_PLUG", "SAC_5P_M12MS_15_PUR_M12FS")
load("@hardware/process.star", "Tee", "Tube")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420")
load("//lib/interfaces.star", "Fill")
load("//lib/parts.star", "Ch4Supply", "LoxSupply")

JunctionBox = Module("junction.star")

field = io(Loop420)
field2 = io(Loop420)
fill = io(Fill)

Presentation(kind = "fuelling skid")

# --- Circuits ------------------------------------------------------------------------
pt301 = Loop420("PT-301")
pt302 = Loop420("PT-302")
# Each valve's circuit at the box's socket, and the tower's pins there and
# at the tower.
fv301_box = DigitalOut24V("FV-301.box")
fv302_box = DigitalOut24V("FV-302.box")
# Pin 1 of each socket, the box's +24 V, which the cordset's brown core
# carries.
x01_up = Net("X01.up")
x02_up = Net("X02.up")
tower_box_1 = Net("TOWER.box.1")
tower_box_2 = Net("TOWER.box.2")
tower_box_3 = Net("TOWER.box.3")
tower_box_4 = Net("TOWER.box.4")
tower_box_5 = Net("TOWER.box.5")
tower_1 = Net("TOWER.1")
tower_2 = Net("TOWER.2")
tower_3 = Net("TOWER.3")
tower_4 = Net("TOWER.4")
tower_5 = Net("TOWER.5")

# --- Lines -----------------------------------------------------------------------------
l301 = Tube("L-301", length = mm(800), pn = bar(40), dn = DN(10))
l302 = Tube("L-302", length = mm(400), pn = bar(40), dn = DN(10))
l303 = Tube("L-303", length = mm(150), pn = bar(40))
l311 = Tube("L-311", length = mm(800), pn = bar(40), dn = DN(10))
l312 = Tube("L-312", length = mm(400), pn = bar(40), dn = DN(10))
l313 = Tube("L-313", length = mm(150), pn = bar(40))

# --- The valves' cordsets ----------------------------------------------------------------
# Pin 4 (black) carries the output and pin 3 (blue) its return; pin 1
# (brown), the box's +24 V, is cut back at the valve.
w301 = SAC_3P_M12MS_50_PUR("W301", length = mm(5000))
w302 = SAC_3P_M12MS_50_PUR("W302", length = mm(5000))

# --- The transmitters' cordsets -----------------------------------------------------------
# Each socket meets its transmitter's M12: pin 1 (brown) the loop's +, pin 3
# (blue) its -, pin 4 (black) the case, which is cut back at JB-1: the case
# is earthed through the process connection.
w311 = SAC_3P_50_PUR_M12FS("W311", length = mm(5000))
w312 = SAC_3P_50_PUR_M12FS("W312", length = mm(5000))

# --- Process ---------------------------------------------------------------------------
LoxSupply("LOX-SUPPLY", port = l301)
fv301 = A9128_0804_4242_F("FV-301", a = l301, b = l302, coil = DigitalOut24V(out = w301.b4, ret = w301.b3),
    tag = "FV-301", purpose = "LOX fill valve")
# The umbilical's hose lands on the tee's second branch.
Tee("T-301", p1 = l302, p2 = fill.lox, p3 = l303, pn = bar(40), dn = DN(10))
UNIK5000F_PTX_G("PT-301", process = l303, loop = pt301, tag = "PT-301", purpose = "LOX supply pressure")
SAC_3P_50_PUR_M12FS_SOCKET("W311.S", face1 = pt301.p, face3 = pt301.n,
    back1 = w311.a1, back3 = w311.a3, back4 = w311.a4, purpose = "W311's M12 socket, on PT-301")
Ch4Supply("LCH4-SUPPLY", port = l311)
fv302 = A9128_0804_4242_F("FV-302", a = l311, b = l312, coil = DigitalOut24V(out = w302.b4, ret = w302.b3),
    tag = "FV-302", purpose = "LCH4 fill valve")
Tee("T-302", p1 = l312, p2 = fill.ch4, p3 = l313, pn = bar(40), dn = DN(10))
UNIK5000F_PTX_G("PT-302", process = l313, loop = pt302, tag = "PT-302", purpose = "LCH4 supply pressure")
SAC_3P_50_PUR_M12FS_SOCKET("W312.S", face1 = pt302.p, face3 = pt302.n,
    back1 = w312.a1, back3 = w312.a3, back4 = w312.a4, purpose = "W312's M12 socket, on PT-302")
NotConnected(w301.b1)
NotConnected(w302.b1)
NotConnected(w311.b4)
NotConnected(w312.b4)

# --- EtherCAT box ----------------------------------------------------------------------
# Output 1 on socket X01 drives FV-301, output 2 on X02 FV-302; X03 feeds the
# status tower, pin for pin.
a1 = EP2028_0032("A1", out1 = fv301_box, out2 = fv302_box, x011 = x01_up, x021 = x02_up,
    x031 = tower_box_1, x032 = tower_box_2, x033 = tower_box_3, x034 = tower_box_4, x035 = tower_box_5,
    purpose = "valves and status tower")
SAC_3P_M12MS_50_PUR_PLUG("W301.P", face1 = x01_up, face3 = fv301_box.ret, face4 = fv301_box.out,
    back1 = w301.a1, back3 = w301.a3, back4 = w301.a4, purpose = "W301's M12 plug, on X01")
SAC_3P_M12MS_50_PUR_PLUG("W302.P", face1 = x02_up, face3 = fv302_box.ret, face4 = fv302_box.out,
    back1 = w302.a1, back3 = w302.a3, back4 = w302.a4, purpose = "W302's M12 plug, on X02")

# --- Status tower ------------------------------------------------------------------------
# Its page states no pin assignment, so which element each pin drives is
# open; the cordset carries all five.
SAC_5P_M12MS_15_PUR_M12FS("W303", a1 = tower_box_1, a2 = tower_box_2, a3 = tower_box_3, a4 = tower_box_4,
    a5 = tower_box_5, b1 = tower_1, b2 = tower_2, b3 = tower_3, b4 = tower_4, b5 = tower_5)
PSD_S_50_CE_M12_5P("H1", face1 = tower_1, face2 = tower_2, face3 = tower_3, face4 = tower_4, face5 = tower_5,
    purpose = "fuelling status")

# --- Junction box ------------------------------------------------------------------------
# The transmitters' cordsets end in JB-1, beside the field harness's leads.
JunctionBox(name = "JB-1", field = field, field2 = field2,
    pt301 = Loop420(p = w311.b1, n = w311.b3), pt302 = Loop420(p = w312.b1, n = w312.b3))

Skid(name = "SKID-1")
