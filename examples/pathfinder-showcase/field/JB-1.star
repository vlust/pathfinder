"""Field junction box JB-1: one bulkhead connector, one terminal strip.

Its io is on both sides of the box: the Han face the harness mates, and the
terminal-side interfaces the short sensor and valve cables land on.
"""

load("//lib/interfaces.star", "Han12", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("//lib/wiring.star", "wire")
load("@pf/quantities.star", "mm2")
load("@pf/assembly.star", "Cabinet")

Terminals = Module("@pf/generics/Terminals.star")
Connector = Module("@pf/generics/Connector.star")

x1    = io("x1", Han12)                        # harness face
rtd   = io("rtd", Rtd2Wire)                    # terminal side, X2:1-2
loop  = io("loop", Loop420)                    # X2:3-4
do    = io("do", array(DigitalOut24V, 2))      # X2:5-8
spare = io("spare", array(Rtd2Wire, 2), optional = True)   # X2:9-12, for whatever the field adds later

X1 = Connector(name = "X1", ITF = Han12, face = x1, gender = "male",
               part = Part(mpn = "09140120303", manufacturer = "Harting"))
x2 = Terminals(name = "X2", n = 12, style = "spring")

# Bulkhead back to terminal a-side, 1:1 with the cabinet's allocation.
for i in range(12):
    wire(X1.back["c%d" % (i + 1)], x2.a[i], gauge = mm2(0.75))

# Terminal b-side is the io.
wire(x2.b[0:2], rtd)
wire(x2.b[2:4], loop)
wire(x2.b[4:6], do[0])
wire(x2.b[6:8], do[1])
wire(x2.b[8:10], spare[0])
wire(x2.b[10:12], spare[1])

# A junction box is a small cabinet: same assembly kind, same drawing convention.
Cabinet(name = "JB-1", enclosure = Part(mpn = "KL 1520.510", manufacturer = "Rittal"), rails = {"R1": [x2]})
