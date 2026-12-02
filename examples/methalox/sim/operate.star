"""The methalox plant at rest, fluidics only, for an operator to work by hand.

No sequence: nothing is commanded but what the operator commands from the
screen. Every valve starts shut, both tanks start nearly empty and at
ambient, and the run goes on in real time until it is ended. To fill the
LOX tank, open its vent VV-102, then the skid valve FV-301 and the fill
valve FV-101, and watch TK-101's level rise and PT-101 read; shut FV-101
and FV-301 and close the vent to see the boil-off raise the pressure.

`pf sim run examples/methalox/sim/operate.star` prints the operator
screen's address.
"""

experiment(
    plant = "../plant.star",
    electrical = OFF,
    # A little liquid in each tank from the last fill, as the other runs start.
    start = {truth("TK-101").m_liq: kg(2), truth("TK-201").m_liq: kg(2)},
    dt = s(0.02),
    pace = 1,
    record = ALL,
)
