"""The circuits this cabinet takes in and gives out.

A class is this project's word for what a net carries: the wiring policy colours by
it, and every net that fills one of these fields carries it.
"""
Dc24 = net("electrical", netclass = "dc24v")
Dc0 = net("electrical", netclass = "dc0v")
Pe = net("electrical", netclass = "pe")
AcL = net("electrical", netclass = "ac-l")
AcN = net("electrical", netclass = "ac-n")

# Single-phase mains, with the protective conductor that arrives with it.
Ac230 = interface(L = AcL, N = AcN, PE = Pe)

# A two-wire contact input: the cabinet sends 24 V out on `feed` and the
# switch returns it on `sig` when it is closed.
DigitalIn24V = interface(feed = Net, sig = Net)

# A switched 24 V output: `out` is driven, `ret` is the load's return.
Switched24V = interface(out = Net, ret = Net)
