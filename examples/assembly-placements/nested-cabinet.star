"""Placing one child of an ordinary module does not place its other children."""
load("@pf/routing.star", "place")
Bank = Module("terminal-bank.star")
Bank(name = "BANK")
Cabinet()
Layout(placements = {"BANK/X1": place((0, 0))},
    source = "Partial nested placement: X2 has no recorded position")
