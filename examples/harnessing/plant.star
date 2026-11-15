"""Harness construction examples, each with a focused drawing and shared hardware imports.

DATA-LINK: a Belden 9842, two twisted pairs, an overall screen and a drain;
the far connector swaps pins 3 and 4, and only the near drain is earthed.
POWER-BREAKOUT: three wire cuts into a splice, a loopback, unused contacts
and a sleeve. MATED-PAIR: two `demo-4` housings that mate because their faces
sit on the same nets; their four cavities are a fit, a wrong wire, an
unknown insulation and an unspecified contact. SPLIT-HARNESS: a trunk and
two legs on its formboard, where W5 is cut 900 mm for 1100 mm of route.
SCHEME-CABLE: a twelve-core generic cable that takes its core colours from
DIN 47100 and records that it did.

A cable is a module of cores, each a component with its own net from end a
to end b. Pair membership joins nothing. The drain lies against the screen,
so landing the drain is landing the screen end. Cut lengths carry no
stripping or service allowance.
"""
ShieldedLink = Module("shielded-link.star")
Breakout = Module("breakout.star")
SchemeCable = Module("scheme-cable.star")
MatedPair = Module("mating.star")
SplitHarness = Module("split-harness.star")
ShieldedLink(name = "DATA-LINK")
Breakout(name = "POWER-BREAKOUT")
SchemeCable(name = "SCHEME-CABLE")
MatedPair(name = "MATED-PAIR")
SplitHarness(name = "SPLIT-HARNESS")
System(name = "HARNESSING")
