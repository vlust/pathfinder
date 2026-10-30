"""The names every sheet starts with.

The evaluator's own builtins are few: `net`, `interface`, `io`, `config`,
`Module`, `Component`, `aspect`, `NotConnected`, `check`, `warn`, `error`,
and the quantity constructors. Everything else an author normally calls is
std, and the handful of names here are the ones a sheet would otherwise
load on its first line every time.

This file and what it loads are evaluated with the builtins alone.
"""
load("@pf/assembly.star", _Board = "Board", _Cabinet = "Cabinet", _Harness = "Harness",
     _Skid = "Skid", _Conductor = "Conductor", _Presentation = "Presentation",
     _require = "require", _Part = "Part")

# The two domains as net types: a type where one is declared (`io(Net)`, a
# pin, an interface field), a constructor where one is made (`pe = Net()`).
Net = net("electrical")
Line = net("fluidic")

Board = _Board
Cabinet = _Cabinet
Harness = _Harness
Skid = _Skid
Conductor = _Conductor
Presentation = _Presentation
require = _require
Part = _Part
