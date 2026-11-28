"""The names every sheet starts with.

The evaluator's own builtins are few: `net`, `interface`, `array`,
`conforms`, `io`, `config`, `Module`, `Interface`, `Component`, `aspect`,
`NotConnected`, `check`, `warn`, `error`, and the quantity constructors. Everything else an author normally calls is
std, and the handful of names here are the ones a sheet would otherwise
load on its first line every time.

This file and what it loads are evaluated with the builtins alone.
"""
load("@pf/assembly.star", _Board = "Board", _Cabinet = "Cabinet", _Harness = "Harness",
     _Skid = "Skid", _System = "System", _Presentation = "Presentation",
     _require = "require", _Part = "Part",
     _OVERVIEW = "OVERVIEW", _ELECTRICAL = "ELECTRICAL", _FLUIDIC = "FLUIDIC",
     _BOX = "BOX", _FRAME = "FRAME", _CONNECTION = "CONNECTION")

# The two domains as net types: a type where one is declared (`io(Net)`, a
# port, an interface field), a constructor where one is made (`pe = Net()`).
"""The electrical net type, `net("electrical")`: a port, an io or an
interface field declared `Net` is electrical, and `Net()` makes a net.
"""
Net = net("electrical")
"""The fluidic net type, `net("fluidic")`: a pipe, a tube or a process
port, and `Line()` makes one.
"""
Line = net("fluidic")
"""The mechanical net type, `net("mechanical")`: a fixing. Every mount on
one fixing moves as one, rigidly, as a bolted joint does; nothing builds a
fixing, so there is no conductor or pipe of it, and articulation is a
component, a pivot, between two fixings. `Fixing()` makes one.
"""
Fixing = net("mechanical")

"""This module is built as one printed circuit board; see `Board`."""
Board = _Board
"""This module is built as one cabinet; see `Cabinet`."""
Cabinet = _Cabinet
"""This module is built as one harness; see `Harness`."""
Harness = _Harness
"""This module is built as one skid; see `Skid`."""
Skid = _Skid
"""This module is the top level; see `System`."""
System = _System
"""How a viewer names and draws this module; see `Presentation`."""
Presentation = _Presentation
"""State a requirement on this module; see `require`."""
require = _require
"""Purchased-part identity; see `Part`."""
Part = _Part

# What `Presentation` takes for its lens and its draw, beside it.
"""The overview lens; see `Presentation`."""
OVERVIEW = _OVERVIEW
"""The electrical lens; see `Presentation`."""
ELECTRICAL = _ELECTRICAL
"""The fluidic lens; see `Presentation`."""
FLUIDIC = _FLUIDIC
"""Drawn closed, as a box; see `Presentation`."""
BOX = _BOX
"""Drawn open, in a frame on the parent's sheet; see `Presentation`."""
FRAME = _FRAME
"""Drawn as a connection; see `Presentation`."""
CONNECTION = _CONNECTION
