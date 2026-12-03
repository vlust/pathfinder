"""Net ties: copper that joins nets on a board at one chosen place.

A net tie is not bought; it is a shape of copper, and Zener's standard
library makes one (`@stdlib/generics/NetTie.zen`). Its pads are separate
ports, each on its own net, and its copper joins them: a trace goes
through it, and the board's rules keep every other path between those nets
off the copper. It belongs beside the generics of `@pf/board.star`; it is
here until that offers one.
"""
load("@pf/board.star", "Generic", "KicadSymbol")
load("@pf/components.star", "ComponentType")

"""A net tie of four pads, 2 mm each, surface mount: four nets meet at one point."""
NetTie4 = ComponentType("hardware.NetTie4",
    pins = {"p1": "1", "p2": "2", "p3": "3", "p4": "4"},
    nets = [{"name": "tie", "ports": ["1", "2", "3", "4"]}],
    footprint = Generic("@stdlib/generics/NetTie.zen", pins = {"1": "P1", "2": "P2", "3": "P3", "4": "P4"},
        args = {"variant": "4_SMD_2.0mm"}),
    # The symbol Zener's NetTie draws a tie of four pads with.
    symbol = KicadSymbol("@pf/symbols/Device/NetTie_4.kicad_sym"),
    doc = """A net tie, four 2 mm pads joined by copper: where four nets become one node.

    The pads are interchangeable. It is on no bill and has no 3D
    model: it is copper.
    """)
