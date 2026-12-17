"""The flight computer's layout, as it was stated: where each part stands,
which nets have a plane, and what the router is told. Running it places
every part and routes the board again:

    pf zen examples/methalox/plant.star
    pcb layout --no-open examples/methalox/vehicle/avionics/flight-computer.pcb/flight-computer.zen
    python3 examples/methalox/vehicle/avionics/flight-computer.layout.py

The positions are the decisions; the tracks follow from them and from
`boardkit`, the tool of the laying-out-boards skill, which says why each
rule here is what it is. A part is named as its sheet names it. Millimetres
from the board's top left corner, y down.

The floor plan follows the headers. J1, J2 and J3 stand along the bottom
edge in the order of the box's receptacles, and above each stands what it
brings: a tank's pressure input, temperature converter and valve switch
above J1 and J2, the bus entry, the buck regulator, the contactor switch
and the RS-485 link above J3. The microcontroller stands at the top, in
the middle of what it reads and drives.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = HERE
while not os.path.isdir(os.path.join(ROOT, ".claude", "skills", "laying-out-boards")):
    ROOT = os.path.dirname(ROOT)
sys.path.insert(0, os.path.join(ROOT, ".claude", "skills", "laying-out-boards"))
from boardkit import Kit

BOARD = os.path.join(HERE, "flight-computer.pcb", "layout", "flight-computer.kicad_pcb")
W, H = 110, 78
k = Kit(BOARD)
k.outline(W, H, radius=3)

# Mounting, 4.5 mm in from each corner.
for name, x, y in [("H1", 4.5, 4.5), ("H2", W - 4.5, 4.5), ("H3", 4.5, H - 4.5), ("H4", W - 4.5, H - 4.5)]:
    k.put(name, x, y)

# The headers along the bottom edge, pin 1 left: LOX, LCH4, power and data.
k.put("J1", 24, 71); k.put("J2", 58, 71); k.put("J3", 90, 71)

# Microcontroller, top centre; its bottom pins face the tanks' circuits.
k.put("U2", 55, 16)
k.put("C6", 46, 15.6, rot=90); k.put("C7", 43, 15.6, rot=90); k.put("C8", 46, 20.5, rot=0)
k.put("R5", 52, 7.5); k.put("D4", 47, 7.5, rot=180)
k.put("J4", 66, 9.5)
k.put("R4", 64, 20.5, rot=0); k.put("C5", 64, 23.5, rot=0); k.put("R3", 68.5, 20.5, rot=0)

def tank(t, x0):
    # Temperature: the converter, its reference resistor and bypasses.
    k.put(t + "-T.U1", x0 + 16, 35.5)
    k.put(t + "-T.R1", x0 + 8, 35.5, rot=90)
    k.put(t + "-T.C1", x0 + 10, 31, rot=0)
    k.put(t + "-T.C2", x0 + 23.5, 32, rot=90)
    k.put(t + "-T.C3", x0 + 13.5, 62.5, rot=0)
    # Pressure: the loop's current limiter above, its shunt and filter below.
    k.put(t + "-P.U1", x0 + 5.5, 47)
    k.put(t + "-P.R1", x0 + 5.5, 53.5)
    k.put(t + "-P.R2", x0 + 8, 62.5, rot=0)
    k.put(t + "-P.R3", x0 + 3, 59, rot=0)
    k.put(t + "-P.C1", x0 + 7.5, 57, rot=0)
    k.put(t + "-P.D1", x0 + 12, 57.5, rot=180)
    # Valves: the switch, its outputs on the left towards the header.
    k.put(t + "-V.U1", x0 + 23, 49)
    k.put(t + "-V.C1", x0 + 23, 42.5)
    k.put(t + "-V.R1", x0 + 30, 45.5); k.put(t + "-V.R2", x0 + 30, 48.5); k.put(t + "-V.R3", x0 + 30, 51.5)

tank("LOX", 8)
tank("CH4", 42)

# Bus entry, above J3: fuse, TVS, reverse diode, and where the returns meet.
k.put("F1", 79, 65.5, rot=90)
k.put("D1", 79, 59.5)
k.put("D2", 80, 52.5)
k.put("NT1", 89, 62)
k.put("C1", 80, 46.5)
k.put("TP1", 76, 41)
# 3.3 V buck regulator.
k.put("U1", 82, 36)
k.put("C3", 82, 32.5)
k.put("L1", 89, 32.5)
k.put("D3", 89, 37.5)
k.put("R1", 80, 40, rot=0); k.put("R2", 84.5, 40, rot=0)
k.put("C4", 95, 33, rot=90)
k.put("TP2", 99, 30); k.put("TP3", 99, 36)
# Contactor switch.
k.put("K.U1", 93, 52); k.put("K.C1", 93, 45.5)
k.put("K.R1", 99.5, 48.5); k.put("K.R2", 99.5, 51.5); k.put("K.R3", 99.5, 54.5)
# RS-485.
k.put("U3", 101.5, 42); k.put("C9", 101.5, 37.5)
k.put("D5", 103.5, 56.5, rot=180); k.put("R6", 103.5, 60.5)
k.put("R7", 104, 66.5, rot=0); k.put("C10", 104, 63.5, rot=0)

# The net tie's copper joins its four pads; nothing else crosses it.
k.net_tie("NT1")
# Each coil switch's exposed pad goes to the ground plane through four vias.
for sw in ("LOX-V.U1", "CH4-V.U1", "K.U1"):
    k.stitch(sw, 25, [(-0.6, -0.9), (0.6, -0.9), (-0.6, 0.9), (0.6, 0.9)])

# Ground and 3.3 V each have an inner layer to themselves; every other net
# is routed on the outer two. What carries a coil's or the bus's current is
# laid wide.
k.plane("power_bus_n", "In1.Cu")
k.plane("+3V3", "In2.Cu")
wide = ["+28V", "+28V-F", "power_bus_p", "power_coil_out", "power_coil_ret", "lox_fill_out", "lox_vent_out",
        "lox_valve_ret", "ch4_fill_out", "ch4_vent_out", "ch4_valve_ret", "SW", "K_out2"]
# The microcontroller's nets go first: everything meets at it.
failed = k.route(wide=wide, clearance=0.16, first="U2")
for line in k.log:
    print(line)
for net, pad, other in failed:
    print("not routed: %s, %s to %s" % (net, pad, other))
print("%d connections not routed; %d stubs trimmed" % (len(failed), k.trim()))
k.save()
