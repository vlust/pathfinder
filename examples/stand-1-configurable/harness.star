"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every
conductor is crimped into a ferrule and lands on its own terminal. Each
conductor runs from the connector's back to its lead; the connector only mates
its face to its back, and a ferrule is how an end is finished, not a
connection.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
conductor_map = config("conductor_map", dict)
length = config("length", mm, default = mm(18000))
cab = io(ITF)
load("@pf/generics.star", "Connector")
load("@hardware/cables.star", "din_cable")
load("@hardware/ferrules.star", "FERRULE_05")

# One conductor per field of the interface the configuration gives, numbered
# and coloured by DIN 47100; which conductor carries which field is the
# configured conductor_map, read where each end is passed.
w1 = din_cable(len(ITF.fields))("W1", length = length)

# Each conductor runs from the connector's back to its lead.
X1 = Connector(name = "X1", ITF = ITF, face = cab, gender = "male", pins = pinout,
    back = ITF(**{field: w1.a[number] for field, number in conductor_map.items()}))

# The conductors' junction-box ends are the leads, each crimped into a ferrule
# here, where the harness is built: one io, a lead for each field the
# configuration gives the interface. The ferrule is stated because JB-1's
# spring terminals are generic: their type states no form, so nothing there
# could choose one.
leads = ITF(**{field: FERRULE_05(w1.b[number]) for field, number in conductor_map.items()})
jb = io(leads)

Harness(name = "W-FIELD-1")
