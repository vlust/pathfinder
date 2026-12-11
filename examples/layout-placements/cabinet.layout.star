load("@pf/generics.star", "MOUNTING")
load("@pf/components.star", "part_with")
"""How CAB-1 is built: a cabinet on a frame with no physical
representation. Where each part sits is cabinet.layout.json."""

Component("FRAME", aspects = {"part": part_with(MOUNTING)})
Cabinet()
