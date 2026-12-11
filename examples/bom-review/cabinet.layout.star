"""How the cabinet is built: one bolt, which connects nothing."""
load("@pf/generics.star", "FASTENER")
load("@pf/components.star", "part_with")

Component("BOLT", aspects = {"part": part_with(FASTENER, thread = "M6")})
Cabinet()
