"""Detailed Assembly review: complete, partial, empty, missing and previous data.

The sheets say what is connected. Where each assembly's hardware sits is the
*.layout.json file beside its sheet, one per assembly.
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
Skid(name = "PLACEMENT-PROOF")
