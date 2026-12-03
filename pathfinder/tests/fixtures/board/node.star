"""A small board, laid out in node.pcb/layout/node.kicad_pcb: placed,
outlined and routed but for LED_A, which is left for the router."""
load("//lib/parts.star", "Header", "Led", "Resistor", "Transceiver")

Sense = Module("sense.star")

vcc = Net("VCC")
gnd = Net("GND")
led_a = Net("LED_A")
sig = Net("SIG")
Header("J1", pins = {"1": vcc, "2": gnd})
Resistor("R1", pins = {"1": vcc, "2": led_a})
Led("D1", a = led_a, k = gnd)
Transceiver("U1", vcc = vcc, gnd = gnd, a = sig, b = sig, re = gnd, de = gnd)
Sense(name = "S1", vcc = vcc, gnd = gnd, sig = sig)
Board(layers = 4)
