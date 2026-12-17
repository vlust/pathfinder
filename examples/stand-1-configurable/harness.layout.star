"""How W-FIELD-1 is built: one cable from the connector's back, a
conductor per field of the interface the configuration gives, its far
ends flying leads crimped into ferrules.

The conductors are numbered and coloured by DIN 47100; which conductor
carries which field is the configured conductor_map. The ferrule is stated
because JB-1's spring terminals are generic: their type states no form, so
nothing there could choose one. Where each lead lands is the plant's to say.
"""
load("@hardware/cables.star", "din_cable")
load("@hardware/ferrules.star", "FERRULE_05")

w1 = din_cable(len(ITF.fields))("W1", length = length,
    **{"a" + number: getattr(X1, field) for field, number in conductor_map.items()})
crimped = [FERRULE_05(w1.b[number]) for number in conductor_map.values()]

# The plug mates with CAB-1's X10; the leads land in JB-1.
bind(cab, X1.face)
bind(jb, w1)
Harness(name = "W-FIELD-1")
