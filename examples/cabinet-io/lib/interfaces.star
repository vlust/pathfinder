"""Circuits this cabinet uses that are not in the shared interface library.

An interface names the conductors a circuit needs. Which terminal point or
which core carries one is a physical allocation, and it belongs to the sheet
that does the allocating rather than here.
"""

# The cabinet's own supply: two poles and the protective conductor that arrives
# with them. PE is in the interface because it arrives on the same feed, not
# because it carries signal.
Dc24V = interface(p = Net, n = Net, pe = Net)

# A two-wire contact input. The cabinet sends 24 V out on `feed`; the switch
# returns it on `sig` when it is closed. Which of the two is "the signal" is a
# question only the wiring answers, so both conductors are named.
DigitalIn24V = interface(feed = Net, sig = Net)
