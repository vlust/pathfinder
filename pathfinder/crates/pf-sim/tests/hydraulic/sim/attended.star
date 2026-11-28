"""The fixture arm at rest, for an operator to work by hand from the
screen: the drive ready and stopped, every loop in manual, the arm in its
drawn pose. Start the drive (U1's run, then its reference), enable the
pressure loop, then move the boom and the stick by their loops'
setpoints or by the valves' commands; foul the filter by hand to see its
switch. `pf sim run` prints the operator screen's address."""

experiment(plant = "../plant.star", control = "../control.star", electrical = OFF, pace = 1)
