"""How JB-1 is built: one rail, reached on both points of every block.

A small box: the harness and the transmitters' cables come in from below,
so one duct runs under the rail and none above it or down the sides,
where the station's policy would lay them.
"""
load("@pf/layout.star", "Duct", "Panel", "Rail", "Row")
load("@hardware/phoenix.star", "CD_40X60_CUS")
load("//lib/policies.star", "Layout")

Panel(
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4),
    ),
    Duct(CD_40X60_CUS))

expose(x1_1, x1_2, x1_3, x1_4)
Cabinet(name = "JB-1", layout = Layout)
