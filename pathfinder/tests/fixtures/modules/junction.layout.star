load("@pf/generics.star", "ENCLOSURE")
load("@pf/components.star", "part_with")
"""JB-1 is a junction box, reached on both sides of X1."""

bind(x1, X1.face)
bind(rtd, X1)
Cabinet(enclosure = part_with(ENCLOSURE))
