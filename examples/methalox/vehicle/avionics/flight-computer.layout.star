"""A1 is built as a four-layer board, reached at its three headers: where
its parts go is its .pcb package and flight-computer.layout.py."""

bind(lox, j1)
bind(ch4, j2)
bind(power, j3)
Board(layers = 4)
