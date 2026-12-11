---
name: laying-out-boards
description: How a board's layout is made by an agent. Use before you place or route a printed circuit board of a Pathfinder project (a sheet that says Board(), its .pcb package and its .kicad_pcb), or change a layout script (*.layout.py).
---

# Laying out a board

A board's sheet is the source and its KiCad board file is the layout, as a
cabinet's `.layout.json` is. This skill is the second stage of the board
crate: layouts made in conversation, each rule recorded with its reason. A
rule that holds across real boards becomes a default of `pf-board` later.

KiCad's rule check and `pf build`'s findings judge a layout; the rules
below say how to meet them. The repository's `examples/` (beside
`pathfinder/`) hold the flight computer's layout script, where several
rules below came from; it is not a template.

## The loop

```sh
pf zen <root sheet>                         # the sheet as a Zener package, <sheet>.pcb/
pcb layout --no-open <sheet>.pcb/<stem>.zen # makes or updates layout/<stem>.kicad_pcb
python3 <sheet>.layout.py                   # places and routes; says what it could not
pcb layout --check <sheet>.pcb/<stem>.zen   # the sync is clean, and KiCad's DRC
pf build <root sheet>                       # the findings, and the board in the viewer
```

`pcb` is Diode's toolchain (`~/.local/bin/pcb`), and the script needs the
Python that has KiCad 10's `pcbnew`. There is no service to call: Diode
removed its MCP server and its `pcb route` command, and what is left for an
agent is the board file itself, KiCad's rule check as the judge, and
`pcb layout`, which keeps what is placed and routed whenever the sheet
changes.

Look at the board after every run. A check that passes says nothing about a
floor plan:

```sh
kicad-cli pcb export svg --layers "F.Cu,B.Cu,Edge.Cuts,F.Fab" --mode-single \
  --exclude-drawing-sheet --page-size-mode 2 -o board.svg <board>.kicad_pcb
rsvg-convert -b white -z 3 board.svg -o board.png
```

## The tool

`boardkit.py`, beside this file, is what a layout script calls: `Kit(board)`
loads the board without what was routed before, `outline`, `put` and
`place` state where things are, `plane`, `net_tie`, `stitch` and `keepout`
state what the router must respect, `route` lays the tracks and `save`
fills the zones and writes the file. Its doc comments say what each does.
It chooses no position. Routing is a maze search on a 0.1 mm grid over the
two outer layers, one connection at a time, with rip-up: a connection that
finds no way goes through what others laid, and those are routed again.

## The rules

Each has its reason and where it came from. All of them are from laying out
the methalox flight computer, 3 Dec 2026: 75 parts, four layers, 110 by
78 mm.

### 1. The script states positions; the tracks follow

A layout script holds the outline, every part's position and rotation, the
planes and the router's instructions. It never holds a track. Change a
position and run it again; do not edit tracks in the board file by script.

**Why:** a position is a decision someone can review in a diff; a track is
what that decision costs. Routing again takes two minutes, and a hand-kept
track is wrong the moment a part moves.

### 2. A part is named as its sheet names it

`k.put("LOX-P.R1", ...)`: the path below the board, joined by dots. Never
KiCad's reference.

**Why:** `pcb` numbers references on its own: the sheet's `U1` was `U8` on
the board, and a module's `U1` was `U1`. The `Path` property `pcb` writes on
each footprint is the only name that stays.

### 3. The floor plan follows the connectors

Stand each connector on the edge it is reached from, in the order of what
it mates with outside the board, and put above each connector the circuits
it brings. The part everything meets at, the microcontroller, stands in the
middle of what it reads and drives.

**Why:** the heavy and the sensitive nets are the ones that leave the
board, and they stay short; what is left to cross the board is logic.

### 4. Leave the pins of a fine part room to turn

Keep 2.5 mm between the pad ends of a part with a pitch of 0.8 mm or less
and the nearest pad of anything else. The tool reserves a straight way out
of every pad of a part with six pads or more, 1.2 mm long (2.4 mm for 32
pads and more), for that pad's net alone.

**Why:** a pin can only leave straight out between its neighbours, and
turns where they end. With a resistor 0.4 mm past that point, a whole side
of a QFN was walled in, and no order of routing could free it. The first
nets routed also closed the microcontroller's remaining pins in until
their way out was reserved.

### 5. Ground and logic supply get an inner layer each

On four layers: ground on `In1.Cu`, the logic supply on `In2.Cu`, as zones
over the whole board. `route` takes every surface pad of a net with a plane
to it through a via beside the pad, never in it. Every other net is routed
on the outer layers; the bus is a wide track, not a plane.

**Why:** two thirds of the pads of a board are on these two nets. With
planes they cost a via each and no routing; without, they are the longest
nets on the board. A via in a pad wicks the solder away.

### 6. What carries current is laid wide, and necks down at a fine pad

Name the nets that carry a coil's or the bus's current in `wide`: 0.5 mm
against 0.2 mm. Where a wide track cannot reach a pad, it is laid narrow
for that connection.

**Why:** 0.5 mm with its clearance does not fit beside a neighbour's pad
at 0.5 mm pitch, and a wide net that fails there is worse than one that is
narrow for a millimetre.

### 7. A net tie is copper: keep out of it

Call `k.net_tie(name)` for every net tie. Its tracks reach their own pad
from outside, nothing runs between its pads, and no via is drilled in it.

**Why:** the footprint is one piece of copper under all its pads, with no
net. A via dropped into it was a hole-clearance error, and a track across
it would short the nets it is there to join at one point only.

### 8. Stitch an exposed pad to its plane

`k.stitch(part, pad, offsets)`: four vias under each power switch's exposed
pad.

**Why:** the pad is how the part loses its heat, and the library's
footprint has no thermal vias of its own.

### 9. Done is what the checks say, and what they do not

A layout is done when the script reports no connection left, `pcb layout
--check` reports no error, and `pf build` has no board finding. Say in the
pull request which warnings remain and why.

**Why:** the flight computer's 13 remaining warnings are reference texts
on the silkscreen that touch each other or a pad. They are real, and not
moving text by script was a choice: say so instead of hiding the count.

## What is not solved

- The router has no notion of a differential pair, a length, a return path
  or a split plane. The RS-485 pair here is short and slow; a faster link
  needs these stated and checked by hand.
- Silkscreen is where the footprints put it.
- Removing many items through `pcbnew`'s Python binding corrupts it; that
  is why `Kit` strips the routing from the file's text before it loads.
