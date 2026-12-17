"""How CAB-RL is built: on three rails of a 400 x 520 mm plate, wired by
the project's policy, reached on its mains and field strips."""
load("//lib/wiring.star", "ControlWiring")
load("//lib/layout.star", "ControlLayout")
load("@pf/layout.star", "Gap", "Panel", "RIGHT", "Rail", "Row")

# --- Panel ---------------------------------------------------------------------
# Top rail: the supply side, mains strip, supply, fuse, then the EtherCAT block
# in bus order, which only this sheet knows. Middle rail: the relays and the
# 24 V distribution. Bottom rail, nearest the cable entry: the field strips.
# The supply has no end brackets of its own, and the bus block takes one only
# on its right, where it is not already held by the fuse's. The top rail is
# at PE: the mains strip's PE block stands on it.
Panel(
    Rail(Row(mains_strip), Gap(mm(10)), Row(supply, ends = None), Gap(mm(10)),
         Row(fuse), Gap(mm(15)), Row(coupler, inputs, outputs, endcap, ends = RIGHT),
         potential = mains.PE),
    Rail(Row(relays), Gap(mm(15)), Row(plus, minus)),
    Rail(Row(switches), Gap(mm(20)), Row(valves)),
    plate = (mm(400), mm(520)))

# Mains lands on X0, each switch and valve on point 1 of its blocks of X2
# and X3.
bind(mains, mains_strip)
bind(in1, switches[0])
bind(in2, switches[1])
bind(in3, switches[2])
bind(in4, switches[3])
bind(out1, valves[0])
bind(out2, valves[1])
bind(out3, valves[2])
bind(out4, valves[3])
Cabinet(name = "CAB-RL", wiring = ControlWiring, layout = ControlLayout)
