"""How JB-1 is built: one rail, reached on both points of every block."""
load("@pf/layout.star", "Panel", "Rail", "Row")
load("//lib/policies.star", "Layout")

Panel(
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4),
    ))

expose(x1_1, x1_2, x1_3, x1_4)
Cabinet(name = "JB-1", layout = Layout)
