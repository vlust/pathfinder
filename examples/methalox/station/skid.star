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
box's type states its M8 EtherCAT jacks X40 and X41 and its 7/8" power
connectors X60 and X61. EtherCAT comes in on X40, from the cabinet's wall;
W304 feeds X60 from CAB-1. X61 is spare.

The lines, the cordsets and that the skid is one are skid.layout.star.
"""
load("@hardware/beckhoff.star", "EP2028_0032", "ZK2030_1200_SOCKET")
load("@hardware/buschjost.star", "A9128_0804_4242_F")
load("@hardware/druck.star", "UNIK5000F_PTX_G")
load("@hardware/phoenix.star", "PSD_S_50_CE_M12_5P", "SAC_3P_50_PUR_M12FS_SOCKET", "SAC_3P_M12MS_50_PUR_PLUG",
     "SAC_5P_M12MS_15_PUR_M12FS")
load("@hardware/process.star", "Tee")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420")
load("//lib/interfaces.star", "Fill", "SkidPower")
load("//lib/parts.star", "Ch4Supply", "LoxSupply")

JunctionBox = Module("junction.star")

field = io(Loop420)
field2 = io(Loop420)
fill = io(Fill)
# EtherCAT in, from the cabinet.
ethercat = io(Link)
power = io(SkidPower)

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

# Each valve's coil, and each transmitter's loop where its cordset lands in
# JB-1. The cordsets that carry them are the layout sheet's.
fv301_coil = DigitalOut24V("FV-301")
fv302_coil = DigitalOut24V("FV-302")
pt301_jb = Loop420("PT-301.jb")
pt302_jb = Loop420("PT-302.jb")
# The case conductor of each transmitter's cordset, at its socket.
w311_case = Net("W311.case")
w312_case = Net("W312.case")

# --- Lines -----------------------------------------------------------------------------
# Each line by its number; its tube, length and rating are the layout
# sheet's.
l301 = Line("L-301")
l302 = Line("L-302")
l303 = Line("L-303")
l311 = Line("L-311")
l312 = Line("L-312")
l313 = Line("L-313")

# --- Process ---------------------------------------------------------------------------
lox_supply = LoxSupply("LOX-SUPPLY", port = l301)
fv301 = A9128_0804_4242_F("FV-301", a = l301, b = l302, coil = fv301_coil,
    tag = "FV-301", purpose = "LOX fill valve")
# The umbilical's hose lands on the tee's second branch.
t301 = Tee("T-301", p1 = l302, p2 = fill.lox, p3 = l303, pn = bar(40), dn = DN(10))
pt301_tx = UNIK5000F_PTX_G("PT-301", process = l303, loop = pt301, tag = "PT-301", purpose = "LOX supply pressure")
w311_s = SAC_3P_50_PUR_M12FS_SOCKET("W311.S", face1 = pt301.p, face3 = pt301.n,
    back1 = pt301_jb.p, back3 = pt301_jb.n, back4 = w311_case, purpose = "W311's M12 socket, on PT-301")
ch4_supply = Ch4Supply("LCH4-SUPPLY", port = l311)
fv302 = A9128_0804_4242_F("FV-302", a = l311, b = l312, coil = fv302_coil,
    tag = "FV-302", purpose = "LCH4 fill valve")
t302 = Tee("T-302", p1 = l312, p2 = fill.ch4, p3 = l313, pn = bar(40), dn = DN(10))
pt302_tx = UNIK5000F_PTX_G("PT-302", process = l313, loop = pt302, tag = "PT-302", purpose = "LCH4 supply pressure")
w312_s = SAC_3P_50_PUR_M12FS_SOCKET("W312.S", face1 = pt302.p, face3 = pt302.n,
    back1 = pt302_jb.p, back3 = pt302_jb.n, back4 = w312_case, purpose = "W312's M12 socket, on PT-302")

# --- EtherCAT box ----------------------------------------------------------------------
# Output 1 on socket X01 drives FV-301, output 2 on X02 FV-302; X03 feeds the
# status tower, pin for pin.
x60 = SkidPower("X60")
w304_s = ZK2030_1200_SOCKET("W304.S", face1 = x60.gndp, face2 = x60.gnds, face3 = x60.fe,
    face4 = x60.us, face5 = x60.up, back1 = power.gndp, back2 = power.gnds, back3 = power.fe,
    back4 = power.us, back5 = power.up, purpose = "W304’s power socket on X60")
a1 = EP2028_0032("A1", x40 = ethercat, out1 = fv301_box, out2 = fv302_box, x011 = x01_up, x021 = x02_up,
    x601 = x60.gndp, x602 = x60.gnds, x603 = x60.fe, x604 = x60.us, x605 = x60.up,
    x031 = tower_box_1, x032 = tower_box_2, x033 = tower_box_3, x034 = tower_box_4, x035 = tower_box_5,
    purpose = "valves and status tower")
# Pin 1 of each plug, the box's +24 V, is cut back at the valve, so its
# conductor is on a net of its own.
w301_p = SAC_3P_M12MS_50_PUR_PLUG("W301.P", face1 = x01_up, face3 = fv301_box.ret, face4 = fv301_box.out,
    back1 = Net("W301.up"), back3 = fv301_coil.ret, back4 = fv301_coil.out, purpose = "W301's M12 plug, on X01")
w302_p = SAC_3P_M12MS_50_PUR_PLUG("W302.P", face1 = x02_up, face3 = fv302_box.ret, face4 = fv302_box.out,
    back1 = Net("W302.up"), back3 = fv302_coil.ret, back4 = fv302_coil.out, purpose = "W302's M12 plug, on X02")

# --- Status tower ------------------------------------------------------------------------
# Its page states no pin assignment, so which element each pin drives is
# open; the cordset carries all five.
SAC_5P_M12MS_15_PUR_M12FS("W303", a1 = tower_box_1, a2 = tower_box_2, a3 = tower_box_3, a4 = tower_box_4,
    a5 = tower_box_5, b1 = tower_1, b2 = tower_2, b3 = tower_3, b4 = tower_4, b5 = tower_5)
PSD_S_50_CE_M12_5P("H1", face1 = tower_1, face2 = tower_2, face3 = tower_3, face4 = tower_4, face5 = tower_5,
    purpose = "fuelling status")

# --- Junction box ------------------------------------------------------------------------
# The transmitters' cordsets end in JB-1, beside the field harness's leads.
jb = JunctionBox(name = "JB-1", field = field, field2 = field2, pt301 = pt301_jb, pt302 = pt302_jb)
