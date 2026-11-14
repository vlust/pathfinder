# Cabinet I/O on sourced hardware

Four field circuits landing on products that exist. The other examples are
built from generic types that still need a product chosen; this one is the
opposite case, and it is here to show what changes when the hardware is real:
the pin numbers stop being the sheet's invention and become the manufacturer's
claim, quoted with the page it came from.

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/cabinet-io/plant.star -o out/cabinet-io
pathfinder/target/debug/pf bom out/cabinet-io/design.json
```

Open `out/cabinet-io/index.html` and enter **CAB-IO**.

| Circuit | Field | Terminal |
| --- | --- | --- |
| TT-101 | Pt100, two-wire | EL3204 channel 1, points 1 and 2 |
| PT-101 | 4…20 mA transmitter | EL3054 channel 1, powered from point 2 and returning into point 1 |
| FV-201 | solenoid coil | EL2008 output 1 on point 1, returning on EL9187 |
| ZS-201 | position switch | fed from the +24 V rail, read on EL1008 input 1 |

## Wired by rule

The cabinet's sheet states no wire. It says which points share a potential,
types the supply's two rails (`Dc24`, `Dc0`), and names the project's policy,
[`lib/wiring.star`](lib/wiring.star): hook-up wire of 0.5 mm², red on a 24 V
potential, blue on 0 V, white on anything else, wired as a star from the
terminal block with the most free points. The build derives the thirteen
wires (W1 to W13), lands each on a free point, nearest first by the measured
layout, and estimates each length from the layout. Select one: its origin
says `Derived · pf-wiring`.

The same policy finishes every wire end: its catalogue is the generic DIN
46228 ferrules of [`ferrules.star`](../../libraries/hardware/ferrules.star),
and each end takes the form its contact allows, so 25 ends get a 0.5 mm²
ferrule and the one on the fuse block, which takes ferrules only from 1 mm²,
goes in bare. The ferrules are on CAB-IO's bill of materials. The field
cables land on the strip at plant level, where no policy applies, and the
check says nothing yet states how their ends are finished.

Every build checks that the wired design has the nodes the sheet states. The
same cabinet wired by hand is the fixture
`pathfinder/tests/fixtures/cabinet-io-authored`, and a test holds the rule to
it: the same points joined, thirteen wires. One colour differs, on purpose.
The transmitter's lead is fed from the EL3054's +24 V point, so the rule makes
it red, where the hand-wired sheet made it white because it is "the loop".
Which convention is right is the project's call; the rule makes the question
visible.

## What is worth looking at

**Channels are not in column order.** Select K2 and read its connection level:
the EL3204 puts channel 1 on points 1 and 2 but channel 2 on 5 and 6, because
the left column is points 1 to 4 and the right is 5 to 8. The EL1008 and EL2008
interleave differently again — input 1 on point 1, input 2 on point 5. A sheet
that assumed either arrangement would be wrong about a real cabinet, so the
types carry the manufacturer's own table and the drawing shows what it says.

**The transmitter is powered by the terminal it reports to.** W102 core 1 does
not carry a signal into the cabinet; it carries 24 V out to PT-101 from the
EL3054's own supply point, and core 2 brings the loop current back. Follow
either one and it stays one potential from the transmitter to the terminal
point, across the block on the strip.

**Two blocks that are not connections.** X1.F1 is a fuse block and its two
points are separate: nothing in the graph crosses it, because a fuse holder
that swings open is not a connection a drawing may assume. ZS-201 is the same
argument in the field — a switch joins nothing until it closes.

**The part that does the commoning is in the drawing.** X1.N1 to X1.N5 are five
separate blue blocks. What makes them one 0 V rail is X1.J, a five-way jumper
bar in their jumper slots, and it appears in the schematic and in the parts
list because it is a thing in the cabinet. Remove it and the rail is five
nodes again. A slot is mounted, never wired, so the policy reads the five
blocks as one group of interchangeable points.

**The power contacts are wiring.** The three contacts running behind the
terminals are pins like any other, so the coupler's Up supply visibly reaches
the EL2008's outputs and the EL9187's front points. The RTD terminal declares
none: it runs from the E-bus and takes nothing from them, and a pin it does not
use is a pin it should not have.

## What this example does not say

The EtherCAT topology. The coupler's two RJ45 ports are not pins — a port is
eight conductors and a screen, not one potential — so nothing here records
which controller the block is on or in what order the terminals communicate.
The sheet does not say where anything sits either. That is
[`cabinet.layout.json`](cabinet.layout.json), a file of its own beside the
cabinet's sheet: a 600 × 400 mm plate with two Phoenix NS 35 rails, three
ducts, the EtherCAT block on one rail in bus order and strip X1 on the other,
each held by CLIPFIX end brackets. Because it is measured, it gives every
derived wire its length (a stated length would be held against the way it has
to go), `pf check` adds up each rail from the parts' datasheet widths and holds
every part against the plate and its neighbours, and the Layout view draws it
to scale. The end cap states a width and no height, so whether the panel is
clear is reported as not known. The rails, ducts and brackets are on the
cabinet's bill.

The strip's own accessories are still not selected: WAGO's end and
intermediate plates and marking strips are not on the bill.
