"""How this project lays out a cabinet its sheet describes: one policy,
stated once. The rail, duct and end bracket every cabinet is built with, and
the spacing between what is on the plate. Which rail a part goes on, and in
what order, is each sheet's own `Panel`."""
load("@pf/layout.star", "LayoutPolicy")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")

ControlLayout = LayoutPolicy(
    rail = NS_35_7_5_PERF,
    duct = CD_40X60_CUS,
    end = CLIPFIX_35,
    gap = mm(10),
    clearance = mm(10),
    margin = mm(30))
