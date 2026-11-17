"""Circuits this cabinet uses that are not in the shared interface library.

An interface names the conductors a circuit needs. Which terminal point or
which core carries one is a physical allocation, and it belongs to the sheet
that does the allocating rather than here.
"""

# What a supply net carries. A class is this project's word for what a net carries;
# a wiring policy colours and sizes by it, and every net that fills one of
# these fields carries it, wherever that net is owned.
Dc24 = net("electrical", netclass = "dc24v")
Dc0 = net("electrical", netclass = "dc0v")
Pe = net("electrical", netclass = "pe")

# The cabinet's own supply: two poles and the protective conductor that arrives
# with them. PE is in the interface because it arrives on the same feed, not
# because it carries signal.
Dc24V = interface(p = Dc24, n = Dc0, pe = Pe)

# A two-wire contact input. The cabinet sends 24 V out on `feed`; the switch
# returns it on `sig` when it is closed. Which of the two is "the signal" is a
# question only the wiring answers, so both conductors are named.
DigitalIn24V = interface(feed = Net, sig = Net)
