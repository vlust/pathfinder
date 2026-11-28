"""The machine at rest, for an operator to work from the screen.

No sequence: nothing is commanded but what the operator commands. The arm
starts in its drawn pose, held by the oil shut in its cylinders; the pump
is stopped, every valve centred, every loop in manual. Fluidics and
mechanics in full, the electrical domain as signals, in real time until the
run is ended.

To move the arm:

1. Set U1.run on, then enable the pressure loop: the pump comes up and PT-1
   settles near its 100 bar setpoint.
2. Enable the boom and the stick loops, and give each a setpoint: ZT-1 from
   0 to 400 mm, ZT-2 from 0 to 300 mm. Each follows at 25 mm/s and settles
   within a couple of millimetres; ZT-3 reads the boom's angle.
3. To stop: back to manual on every loop, which centres the valves and
   takes the pump's reference to 0, then U1.run off. The emergency stop S1
   is read by its input; at this depth its wiring is not simulated.

A valve can be commanded by hand while its loop is in manual: YV-1 and YV-2
take -1 to 1, open P to A at +1.

Left alone, the arm sinks: a closed-centre spool valve is not leak-free
(its leakage is assumed, 0.1 l/min at 100 bar), and with no load-holding
valve on the cylinders the boom comes down about 10 mm a minute, 100 mm in
ten. A loop that is on holds it; a machine that has to hold a load parked
needs pilot-operated check valves at the cylinders, which this one has not.

`pf sim run examples/hydraulic-arm/sim/operate.star` prints the operator
screen's address.
"""

experiment(
    plant = "../plant.star",
    control = "../control.star",
    electrical = OFF,
    dt = s(0.02),
    pace = 1,
    record = ALL,
)
