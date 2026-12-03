"""Detailed Layout review: complete, partial, empty, missing and previous data.

The sheets say what is connected. Where each assembly's hardware sits is the
*.layout.json file beside its sheet, one per assembly.

CAB-1 has UNPLACED, real hardware with no recorded position: it stays in the
tree and the Schematic, and no position is invented for it. In NESTED only
BANK/X1 is placed. EMPTY has an explicitly empty layout. FRAME has no
physical representation. PCB-PLACED is a board nobody has laid out: its
layout is a KiCad board file that `pcb layout` makes, and it has none yet.
`include_cabinet = False` against the default shows a removed cabinet whose
old layout is still inspectable.
"""
include_cabinet = config("include_cabinet", bool, default = True)
Panel = Module("cabinet.star")
Nested = Module("nested-cabinet.star")
BoardModule = Module("board.star")
Empty = Module("empty.star")
def cabinet():
    if include_cabinet:
        Panel(name = "CAB-1")

cabinet()
Nested(name = "NESTED")
BoardModule(name = "PCB-PLACED")
Empty(name = "EMPTY")
System(name = "PLACEMENT-PROOF")
