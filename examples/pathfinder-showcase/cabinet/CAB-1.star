"""Control cabinet CAB-1. This file *is* the cabinet drawing (pathfinder.md §3).

DIN-rail devices, terminals, relays, internal wiring: a schematic whose
leaves happen to be industrial parts. Its io is what leaves the enclosure:
mains in, one field bulkhead connector out.
"""

load("//lib/interfaces.star", "Mains230", "Han12", "Supply24V", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("//lib/wiring.star", "wire", "relay_output")
load("@pf/quantities.star", "mm2", "A")
load("@pf/ethercat.star", "chain")
load("@pf/assembly.star", "Cabinet")

Psu       = Module("@pf/parts/beckhoff/PS1022.star")
Ek1100    = Module("@pf/parts/beckhoff/EK1100.star")
EL3202    = Module("//devices/EL3202.star")
EL3052    = Module("//devices/EL3052.star")
EL2008    = Module("//devices/EL2008.star")
Ipc       = Module("//devices/Ipc.star")
Vdb       = Module("//devices/ValveDriverBoard/ValveDriverBoard.star")
Terminals = Module("@pf/generics/Terminals.star")
Connector = Module("@pf/generics/Connector.star")
Fuse      = Module("@pf/generics/Fuse.star")

mains = io("mains", Mains230)
x10   = io("x10", Han12)        # field bulkhead face; W-FIELD-1 mates here

# ---------------------------------------------------------------- power --

g1  = Psu(name = "G1", mains = mains)                 # 230 V -> 24 V, 10 A
sup = g1.out                                          # a Supply24V bundle; port handles are nets
f1  = Fuse(name = "F1", a = sup.p, rating = A(2))     # field 24 V branch
field_sup = Supply24V(p = f1.b, n = sup.n)

# ------------------------------------------------------------- controls --

plc = Ipc(name = "PLC-1", host = "plc-1", supply = sup)

# EtherCAT: instances are named by function, addresses are allocated from
# list order at evaluation. Inserting a terminal shifts `device_id`, not names.
ec = chain(
    name     = "EC1",
    master   = plc.ec,
    coupler  = Ek1100(name = "A1", supply = sup),
    terminals = [
        EL3202(name = "A_RTD"),                       # ec:2
        EL3052(name = "A_AI"),                        # ec:3
        EL2008(name = "A_DO", supply = field_sup),    # ec:4
    ],
)
a_rtd, a_ai, a_do = ec.terminals

vdb = Vdb(name = "VDB-1", supply = field_sup, can = plc.can, node_id = 0x21)

# ------------------------------------------------------- field terminals --

x1  = Terminals(name = "X1", n = 12)          # a-side: internal, b-side: to bulkhead
X10 = Connector(name = "X10", ITF = Han12, face = x10, gender = "female",
                part = Part(mpn = "09140120303", manufacturer = "Harting"))

# Terminal allocation. This table is the only place it exists; every export
# (label list, harness pinout, test program) is generated from it.
rtd  = Rtd2Wire(p = x1.a[0], n = x1.a[1])          # X1:1-2
loop = Loop420(p = x1.a[2], n = x1.a[3])           # X1:3-4
do0  = DigitalOut24V(out = x1.a[4], ret = x1.a[5]) # X1:5-6  fill valve, via relay
do1  = DigitalOut24V(out = x1.a[6], ret = x1.a[7]) # X1:7-8  vent valve, via VDB
                                                   # X1:9-12 spare

wire(a_rtd.inputs[0], rtd, colour = "WH")
wire(a_ai.inputs[0], loop, colour = "WH")
k1 = relay_output(name = "K1", do = a_do.outputs[0], supply = field_sup, field = do0)
wire(vdb.outputs[0], do1, gauge = mm2(0.75))

for i in range(12):
    wire(x1.b[i], X10.back["c%d" % (i + 1)], gauge = mm2(0.75))

# -------------------------------------------------------------- assembly --
#
# Rail assignment and order are geometry (pathfinder.md §9): declared here
# as the design's intent, owned by the panel layout. The EtherCAT chain
# order is *not* geometry - it is bus topology - and is already fixed above.
Cabinet(
    name      = "CAB-1",
    enclosure = Part(mpn = "AE 1380.500", manufacturer = "Rittal"),   # 600x760x350
    rails     = {"R1": [g1, f1, plc], "R2": [ec, vdb], "R3": [k1, x1]},
    layout    = "./panel/",
)
