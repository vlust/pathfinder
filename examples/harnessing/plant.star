"""Harness construction examples, each with a focused drawing and shared hardware imports."""
ShieldedLink = Module("shielded-link.star")
Breakout = Module("breakout.star")
ShieldedLink(name = "DATA-LINK")
Breakout(name = "POWER-BREAKOUT")
