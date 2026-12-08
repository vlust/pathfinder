"""How CAB-1 is built: a cabinet on a frame with no physical
representation. Where each part sits is cabinet.layout.json."""

Component("FRAME", aspects = {"part": Part(kind = "mounting-frame")})
Cabinet()
