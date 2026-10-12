"""Placing one child of an ordinary module does not place its other children.

nested-cabinet.layout.json places BANK/X1 and says nothing of BANK/X2.
"""
Bank = Module("terminal-bank.star")
Bank(name = "BANK")
Cabinet()
