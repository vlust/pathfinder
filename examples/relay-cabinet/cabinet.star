"""I/O cabinet: a Beckhoff EtherCAT block reading four switches and driving
four valves through Phoenix interface relays, fed from mains by a Phoenix
power supply.

Mains lands on strip X0 and feeds the supply G1. Its 24 V output is fused at
F1 and distributed on strip X1, whose +24 V and 0 V blocks are each commoned
by plug-in bridges. The coupler K1 takes both its supplies from that rail.
The input terminal K2 reads four field switches on strip X2. The output
terminal K3 drives the coils of relays KA1 to KA4; each relay's normally open
contact switches +24 V out to a valve on strip X3, and the valve returns on
0 V.

The relays are what separates the EtherCAT outputs from the field: a coil
draws 9 mA from an output that may source 0.5 A, and the contact carries up
to 6 A that the output never sees. A relay's contacts join nothing in the
design, so a trace from +24 V stops at the contact and the valve is a
potential of its own.

This sheet states no wire. The project's wiring policy derives them from the
potentials stated here, lands each on the nearest free point the layout
gives, and finishes every stranded end with a ferrule.

Where everything sits is the `Panel` at the end of this sheet: which rail
each part is on and in what order, never a coordinate. `pf-cabinet` derives
every millimetre from the parts' datasheets and the project's layout
policy, `lib/layout.star`: positions along each rail, the rails' spacing,
the ducts, the end brackets, and each strip's end cover.
"""
load("//lib/interfaces.star", "Ac230", "Dc0", "Dc24", "DigitalIn24V", "Pe", "Switched24V")
load("//lib/wiring.star", "ControlWiring")
load("//lib/layout.star", "ControlLayout")
load("@pf/layout.star", "Gap", "Panel", "Rail", "Row")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL9011")
load("@hardware/phoenix.star", "FBS_2_5", "FBS_5_5", "PLC_RSC_24DC_21", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE",
     "PT_4_HESI", "QUINT4_PS_1AC_24DC_5")

mains = io("mains", Ac230)
in1 = io("in1", DigitalIn24V)
in2 = io("in2", DigitalIn24V)
in3 = io("in3", DigitalIn24V)
in4 = io("in4", DigitalIn24V)
out1 = io("out1", Switched24V)
out2 = io("out2", Switched24V)
out3 = io("out3", Switched24V)
out4 = io("out4", Switched24V)
Presentation(kind = "control cabinet", lens = "electrical")

# The power contacts run along the EtherCAT block behind the terminals. PE
# reaches them, and the earth block's foot, through the mounting rail.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Pe("PE-RAIL")

# The supply's output before and after its fuse, and the 0 V rail.
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")

# --- Mains in, supply, fuse ----------------------------------------------------
mains_strip = [
    PT_2_5("X0.L", p1 = mains.L, purpose = "mains L"),
    PT_2_5_BU("X0.N", p1 = mains.N, purpose = "mains N"),
    PT_2_5_PE("X0.PE", p1 = mains.PE, rail = pe_rail, purpose = "protective earth")]
supply = QUINT4_PS_1AC_24DC_5("G1", L = mains.L, N = mains.N, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
fuse = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")

# --- 24 V distribution ---------------------------------------------------------
# Six gray blocks are the +24 V rail and six blue ones the 0 V rail. A
# five-way bridge commons the first five of each and a two-way bridge, in the
# second slot of the function shaft, carries it on to the sixth. Without the
# bridges they are twelve separate blocks. Eleven wires leave each rail, and
# six blocks give twelve points.
def rail(block, name, potential, purpose):
    blocks = [block("X1.%s%d" % (name, i + 1), pins = {"1": potential} if i == 0 else {},
                    purpose = purpose) for i in range(6)]
    FBS_5_5("X1.B%s1" % name, pins = {str(i + 1): blocks[i].bridge for i in range(5)})
    FBS_2_5("X1.B%s2" % name, p1 = blocks[4].bridge, p2 = blocks[5].bridge)
    return blocks

plus = rail(PT_2_5, "P", fused, "+24 V distribution")
minus = rail(PT_2_5_BU, "M", zero_v, "0 V distribution")

# --- EtherCAT block ------------------------------------------------------------
coupler = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
inputs = EL1008("K2", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
outputs = EL2008("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
endcap = EL9011("K4")

# --- Interface relays ----------------------------------------------------------
# Each coil is driven by one output and returns on 0 V. The common takes
# +24 V, the normally open contact gives it to the field, and the normally
# closed one is not used.
coils = [outputs.out1, outputs.out2, outputs.out3, outputs.out4]
relays = [PLC_RSC_24DC_21("KA%d" % (i + 1), A1 = coils[i], A2 = zero_v, c11 = fused,
                          c12 = NotConnected(), purpose = "valve %d interface relay" % (i + 1))
          for i in range(4)]

# --- Field strips --------------------------------------------------------------
# X2: each switch is fed from +24 V on one block and returns into its input on
# the next. X3: each valve takes its relay's contact on one block and returns
# on 0 V on the next.
def switch(i, field, read):
    return [PT_2_5("X2.%d" % (2 * i + 1), p1 = field.feed, p2 = fused),
            PT_2_5("X2.%d" % (2 * i + 2), p1 = field.sig, p2 = read)]

def valve(i, field, contact):
    return [PT_2_5("X3.%d" % (2 * i + 1), p1 = field.out, p2 = contact),
            PT_2_5_BU("X3.%d" % (2 * i + 2), p1 = field.ret, p2 = zero_v)]

switches = [switch(i, field, read) for i, (field, read) in enumerate(
    [(in1, inputs.in1), (in2, inputs.in2), (in3, inputs.in3), (in4, inputs.in4)])]
valves = [valve(i, field, relays[i].c14) for i, field in enumerate([out1, out2, out3, out4])]

# --- Panel ---------------------------------------------------------------------
# Top rail: the supply side, mains strip, supply, fuse, then the EtherCAT block
# in bus order, which only this sheet knows. Middle rail: the relays and the
# 24 V distribution. Bottom rail, nearest the cable entry: the field strips.
# The supply has no end brackets of its own, and the bus block takes one only
# on its right, where it is not already held by the fuse's.
Panel(
    Rail(Row(mains_strip), Gap(mm(10)), Row(supply, ends = None), Gap(mm(10)),
         Row(fuse), Gap(mm(15)), Row(coupler, inputs, outputs, endcap, ends = "right")),
    Rail(Row(relays), Gap(mm(15)), Row(plus, minus)),
    Rail(Row(switches), Gap(mm(20)), Row(valves)),
    plate = (mm(400), mm(520)))

Cabinet(name = "CAB-RL", wiring = ControlWiring, layout = ControlLayout)
