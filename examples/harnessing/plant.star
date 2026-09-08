"""Harness construction examples, each with a focused drawing and shared hardware imports."""
ShieldedLink = Module("shielded-link.star")
Breakout = Module("breakout.star")
SchemeCable = Module("scheme-cable.star")
MatedPair = Module("mating.star")
ShieldedLink(name = "DATA-LINK")
Breakout(name = "POWER-BREAKOUT")
SchemeCable(name = "SCHEME-CABLE")
MatedPair(name = "MATED-PAIR")
