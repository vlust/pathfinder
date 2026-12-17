"""How a terminal strip is built, wherever it is fitted: one unit on a
rail, its terminals side by side in position order, spares included, and
both sides of every used terminal landed on from outside."""

Strip([terminals[p] for p in available])
bind(a, **{f: terminals[p].a for f, p in assigned.items()})
bind(b, **{f: terminals[p].b for f, p in assigned.items()})
