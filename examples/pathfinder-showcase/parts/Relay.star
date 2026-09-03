"""Plug-in relay, 24 VDC coil, one changeover contact. Phoenix PLC-RSC.

Same domain on both sides, but still a declared behaviour: the contact is a
*conditional* continuity, and a trace from a DO channel only steps across it
because this line says so.
"""

load("//lib/interfaces.star", "DigitalOut24V", "DryContact")
load("@pf/behaviour.star", "continuity", "energised")
load("@pf/quantities.star", "A")

coil    = io("coil", DigitalOut24V)
contact = io("contact", DryContact)

Component(
    name   = "K",
    prefix = "K",
    part   = Part(mpn = "2966171", manufacturer = "Phoenix Contact"),
    pins   = {"A1": coil.out, "A2": coil.ret, "11": contact.a, "14": contact.b},
    ratings = {"contact": A(6)},
    behaviours = [continuity(contact.a, contact.b, when = energised(coil))],
)
