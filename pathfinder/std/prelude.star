"""The names every sheet starts with.

The evaluator's own builtins are few: `net`, `interface`, `array`,
`conforms`, `io`, `config`, `Module`, `Interface`, `Component`, `aspect`,
`NotConnected`, `File`, `check`, `warn`, `error`, and the quantity constructors. Everything else an author normally calls is
std, and the handful of names here are the ones a sheet would otherwise
load on its first line every time.

This file and what it loads are evaluated with the builtins alone.
"""
load("@pf/assembly.star", _Board = "Board", _Cabinet = "Cabinet", _Harness = "Harness", _Rack = "Rack",
     _Strip = "Strip", _Skid = "Skid", _System = "System", _Presentation = "Presentation", _Function = "Function", _Bond = "Bond",
     _require = "require",
     _OVERVIEW = "OVERVIEW", _ELECTRICAL = "ELECTRICAL", _FLUIDIC = "FLUIDIC", _NETWORK = "NETWORK",
     _BOX = "BOX", _FRAME = "FRAME", _CONNECTION = "CONNECTION")
load("@pf/components.star", _Channel = "Channel", _Part = "Part")

# The domains as net types: a type where one is declared (`io(Net)`, a
# port, an interface field), a constructor where one is made (`pe = Net()`).
"""The electrical net type, `net("electrical")`: a port, an io or an
interface field declared `Net` is electrical, and `Net()` makes a net.
"""
Net = net("electrical")
"""The fluidic net type, `net("fluidic")`: a pipe, a tube or a process
port, and `Line()` makes one.
"""
Line = net("fluidic")
"""The network net type, `net("network")`: a link between two jacks, which
a cord plugged into both builds, and `Link()` makes one.
"""
Link = net("network")

"""This module is built as one printed circuit board; see `Board`."""
Board = _Board
"""This module is built as one cabinet; see `Cabinet`."""
Cabinet = _Cabinet
"""This module is built as one harness; see `Harness`."""
Harness = _Harness
"""This module is built as one 19-inch rack; see `Rack`."""
Rack = _Rack
"""This module is built as one terminal strip; see `Strip`."""
Strip = _Strip
"""This module is built as one skid; see `Skid`."""
Skid = _Skid
"""This module is the top level; see `System`."""
System = _System
"""How a viewer names and draws this module; see `Presentation`."""
Presentation = _Presentation
"""Frame the parts that do one job together on a schematic; see `Function`."""
Function = _Function
"""Bond a circuit to earth at one point, through one part; see `Bond`."""
Bond = _Bond
"""State a requirement on this module; see `require`."""
require = _require
"""State a channel this module reads or drives over its nets; see `Channel`."""
Channel = _Channel
"""The values of a part, as its type states them; see `Part`."""
Part = _Part

# What `Presentation` takes for its lens and its draw, beside it.
"""The overview lens; see `Presentation`."""
OVERVIEW = _OVERVIEW
"""The electrical lens; see `Presentation`."""
ELECTRICAL = _ELECTRICAL
"""The fluidic lens; see `Presentation`."""
FLUIDIC = _FLUIDIC
"""The network lens; see `Presentation`."""
NETWORK = _NETWORK
"""Drawn closed, as a box; see `Presentation`."""
BOX = _BOX
"""Drawn open, in a frame on the parent's sheet; see `Presentation`."""
FRAME = _FRAME
"""Drawn as a connection; see `Presentation`."""
CONNECTION = _CONNECTION
