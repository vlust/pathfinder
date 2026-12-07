"""How a terminal strip is built, wherever it is fitted: one unit on a
rail, its terminals side by side in position order, spares included, and
both sides of every used terminal landed on from outside."""

expose(*used.values())
RailUnit([terminals[p] for p in available])
