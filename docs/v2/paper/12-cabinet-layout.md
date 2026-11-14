# 12 · Two DIN rails, placements, a duct

**Stresses:** the cabinet layout as a file of its own, owned by a cabinet
crate; what the schematic must provide for a trivial autolayout; wire lengths
estimated from placement; and the point where a value computed in the layout
wants to flow back into the schematic, which is the back-annotation question.

## Hardware

Design 02's cabinet. Two 35 mm rails in a 600 × 400 enclosure. Rail 1 holds
the EtherCAT block K1 to K7; rail 2 holds strip X1. A wiring duct runs
between them.

## Authoring, layout

> The format below is the one this design was written with. Since 14 Nov a
> measured layout has a `panel`, rails list what they hold in order with no
> offsets, and rails, ducts and brackets name library parts; see
> [decisions.md](../decisions.md), "Schematic and layout; the panel at scale".

```jsonc
// cabinet-io.layout.json, owned by pf-cabinet
{"assembly": "plant/CAB-IO", "units": "mm",
 "enclosure": {"width": 600, "height": 400},
 "rails": {"R1": {"at": [50, 300], "length": 500}, "R2": {"at": [50, 100], "length": 500}},
 "ducts":  {"D1": {"from": [50, 200], "to": [550, 200], "width": 40}},
 "placements": {
   "K1": {"rail": "R1", "offset": 0},  "K2": {"rail": "R1", "offset": 44},  "K3": {"rail": "R1", "offset": 56},
   "K4": {"rail": "R1", "offset": 68}, "K5": {"rail": "R1", "offset": 80},  "K6": {"rail": "R1", "offset": 92},
   "K7": {"rail": "R1", "offset": 104},
   "X1.1": {"rail": "R2", "offset": 0}, "X1.2": {"rail": "R2", "offset": 5.2}, …, "X1.J": {"rail": "R2", "offset": 41.6}},
 "source": "authored"}
```

Everything here is a function of position and nothing else. The widths it
needs (EK1100 44 mm, EL terminals 12 mm, TopJobS 2002 5.2 mm) come from the
part aspect in the schematic, which is where a datasheet dimension belongs.

## Derived, by the cabinet crate

**Rail fill.** R1: 116 mm of 500 used. R2: 46.8 mm used. A pass.

**Device positions** for the panel drawing and the mounting drawing.

**Wire length estimate.** For each wire in the cabinet (a component with a
net of its own whose two ports' module nets reach placed components), route from the first
port's terminal position down to the duct, along it, and up to the second:

| Wire | From | To | Estimated | Authored | Outcome |
|---|---|---|---|---|---|
| W-T1 | X1.1 at (50, 100) | K2:1 at (94, 300) | 290 mm | 320 mm | pass, 30 mm slack |
| W-P1 | X1.3 at (60, 100) | K3:2 at (106, 300) | 290 mm | 300 mm | pass |
| W-F1 | X1.F1 | X1.L | 60 mm | 90 mm | pass |

**Trivial autolayout.** Given only the schematic, place the EtherCAT block
in bus order (the E-bus fixes it), place X1's terminals in the order their
field io fields appear, and choose which rail is nearer by counting wires:
that is a one-page algorithm, and it produces the file above. Everything it
needed, it read from the schematic: who is wired to whom, part widths, the
bus order from the instantiation order.

**Duct fill.** The sum of the wires' insulation diameters crossing each duct
section against the duct's width: pass.

## The back-annotation question, concretely

The cut list in design 01 reads `length` from each wire's attributes. In this
cabinet half the wires were authored with a length and half could have been
left unstated and estimated here. Where does the estimate go?

| Option | Mechanism | Cost |
|---|---|---|
| A. Two inputs to the cut list | The cut list reads the schematic and the layout file, preferring authored length and falling back to estimated. | Every consumer that wants a length learns about layout files. The schematic stays pure. |
| B. Back-annotate | The cabinet crate writes `attributes.length` with provenance `derived by cabinet layout` into the evaluated design before consumers run. | One mechanism (v1's overlay without the layout half). Consumers stay ignorant of layout. The design has two inputs. |
| C. Generated source | The cabinet crate writes `cabinet-io.lengths.star`, which the sheet loads. | No new mechanism at all. Source is the only truth. The generated file is checked in and can drift. |

Decided after this design was written: an authored length is a constraint,
not the only source. A value is authored, input, or derived, resolved in
that order, with the source recorded as provenance and a disagreement
reported as a finding (the W-T1 row above is that finding, passing). The
mechanism is B's provenance with C's transport: a tool, or a query against a
company parameter database, produces a generated file or CLI values that the
hermetic evaluation takes as input. The kernel records the source and
resolves nothing. See [kernel.md](../kernel.md), Attributes.

## What the schematic had to contain

Instance paths, the wiring (who shares a net with whom), part widths from
datasheets, and the bus order. All present for other reasons. The layout
file referenced the schematic by path and never the other way round, which
is the KiCad schematic-to-board relationship, as asked.

## Verdict

Nothing in the kernel. The cabinet crate is the mirror of the harness crate
in design 04: its own file, its own checks, its own trivial autolayout, and
one shared need, a length flowing back, that is deferred with three concrete
options on the table.
