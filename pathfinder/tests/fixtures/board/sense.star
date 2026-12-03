"""A divider's worth of parts below the board, so a footprint's path has
dots in it: S1.C1.C is plant/N1/S1/C1."""
load("//lib/parts.star", "Capacitor", "Resistor")

vcc = io(Net)
gnd = io(Net)
sig = io(Net)
Capacitor("C1", pins = {"1": vcc, "2": gnd})
Resistor("R2", pins = {"1": sig, "2": gnd})
