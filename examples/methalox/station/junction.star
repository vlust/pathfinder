"""Junction box JB-1 on the skid: where the field harness from the cabinet
ends, and each instrument's cable begins.

The field harness's leads land on point 1 of each block; each transmitter's
cordset lands on point 2.

    Rail 1  X1.1 … X1.4
"""
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@hardware/phoenix.star", "PT_2_5")
load("@hardware/interfaces.star", "Loop420")
load("//lib/policies.star", "Layout")

field = io(Loop420)
field2 = io(Loop420)
pt301 = io(Loop420)
pt302 = io(Loop420)

Presentation(kind = "junction box", lens = ELECTRICAL)

x1_1 = PT_2_5("X1.1", p1 = field.p, p2 = pt301.p, purpose = "PT-301 loop supply")
x1_2 = PT_2_5("X1.2", p1 = field.n, p2 = pt301.n, purpose = "PT-301 loop return")
x1_3 = PT_2_5("X1.3", p1 = field2.p, p2 = pt302.p, purpose = "PT-302 loop supply")
x1_4 = PT_2_5("X1.4", p1 = field2.n, p2 = pt302.n, purpose = "PT-302 loop return")

Panel(
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4),
    ))

Cabinet(name = "JB-1", layout = Layout)
