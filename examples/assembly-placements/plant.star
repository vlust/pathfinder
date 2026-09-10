"""Detailed Assembly review: complete, partial, empty, missing and previous data."""
load("@pf/routing.star", "place")

include_cabinet = config("include_cabinet", bool, default = True)
complete_layout = config("complete_layout", bool, default = False)
Panel = Module("cabinet.star")
Nested = Module("nested-cabinet.star")
BoardModule = Module("board.star")
Empty = Module("empty.star")
def cabinet():
    if include_cabinet:
        Panel(name = "CAB-1", complete_layout = complete_layout)

cabinet()
Nested(name = "NESTED")
BoardModule(name = "PCB-PLACED", placed = True)
Empty(name = "EMPTY")
Skid(name = "PLACEMENT-PROOF")
Layout(placements = {
    "NESTED": place((260, 0)),
    "PCB-PLACED": place((0, 180)),
    "EMPTY": place((260, 180)),
} | ({"CAB-1": place((0, 0))} if include_cabinet else {}),
    source = "Review sheet: authored arrangement, not measured positions")
