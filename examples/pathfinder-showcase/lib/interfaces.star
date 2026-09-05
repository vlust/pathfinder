"""Interfaces shared by the whole stand. One file, all domains.

An interface is a named bundle of nets, exactly as in Zener. Which domain a
field lives in follows from its net type:

    Net              electrical
    Line             fluidic
    Signal(quantity) software

Nothing here is a special language feature. `Rtd2Wire` is a value.
"""

load("@pf/quantities.star", "V", "mm2")
load("@pf/harness.star", "CableSpec")

# ------------------------------------------------------------- electrical --
#
# A field of an interface that is not a net type is an attribute of the
# interface, not a port. `cable` is the cable spec the signal class implies
# (pathfinder.md §9, "Where Pathfinder stops and CAD starts"): Cable.star
# takes it as its default, so a call site names only what deviates.

Rtd2Wire      = interface(p = Net, n = Net,
                          cable = CableSpec(gauge = mm2(0.5), shield = "braid", twisted = True, class_ = "analogue"))
Loop420       = interface(p = Net, n = Net,          # 4-20 mA, two-wire, loop powered
                          cable = CableSpec(gauge = mm2(0.5), shield = "braid", twisted = True, class_ = "analogue"))
DigitalOut24V = interface(out = Net, ret = Net,      # switched 24 V and its return
                          cable = CableSpec(gauge = mm2(0.75), shield = None, twisted = False, class_ = "switched"))
Supply24V     = interface(p = Power(voltage = V(24)), n = Ground)
DryContact    = interface(a = Net, b = Net)
Can           = interface(h = Net, l = Net, shd = Net,
                          cable = CableSpec(gauge = mm2(0.34), shield = "braid", twisted = True, class_ = "bus", impedance = 120))
EBus          = interface(tx_p = Net, tx_n = Net, rx_p = Net, rx_n = Net)   # EtherCAT terminal backplane
Mains230      = interface(l = Net, n = Net, pe = Net)

# Connector faces are interfaces too: a bundle of contact nets. The parent
# passes one face to *both* connector components that mate on it; the mating
# check is "exactly one male and one female connector on this bundle".
Han12 = interface(**{"c%d" % i: Net for i in range(1, 13)})   # Harting Han-Modular, 12 contacts
M12A4 = interface(c1 = Net, c2 = Net, c3 = Net, c4 = Net)      # M12 A-coded, 4 pin

# ---------------------------------------------------------------- fluidic --
#
# A fluid port is a single `Line` and needs no interface wrapper. Fittings
# carry DN and PN on the component side; the fluidic domain checks that all
# ports on one node agree.
