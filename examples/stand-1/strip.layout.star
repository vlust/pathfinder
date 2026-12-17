"""How a terminal strip is built, wherever it is fitted: one unit on a
rail, its eight terminals side by side, and both sides of each landed on
from outside."""

blocks = Strip(t1, t2, t3, t4, t5, t6, t7, t8)
bind(a, blocks)
bind(b, blocks)
