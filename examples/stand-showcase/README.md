# Stand showcase

A working starting project for demonstrations and new features: Stand 1's GN2
process train, a sourced control cabinet, a removable field harness, and a
junction box. Edit the named equipment and allocations in these sheets.

From the repository root:

```sh
bash examples/stand-showcase/build-demo.sh
```

Open [the baseline viewer](../../out/stand-showcase/index.html). The script also
builds three comparisons and exports the connection schedule, cut list, BOM,
and engineering findings next to the baseline. It requires stable Rust/Cargo.

For ongoing development:

```sh
bash pathfinder/run watch examples/stand-showcase/plant.star -o out/stand-showcase-live --against out/stand-showcase/design.json --serve 127.0.0.1:0
```

The printed preview URL updates when source files change. The baseline stays
fixed for the watch session. Re-run the demo script to reset all comparisons.
Zed also has **check showcase**, **build showcase comparisons**, and **watch
showcase** tasks.

## What is connected

| Layout | Hardware and purpose |
| --- | --- |
| CAB-1 | Beckhoff EK1100, EL3204 RTD input, EL3054 current input, EL2008 outputs, EL1008 inputs, EL9187 return distribution, EL9011 end cap; WAGO TOPJOB S blocks, fuse holder and jumper; individual cabinet wire cuts |
| W-FIELD-1 | Three Phoenix Contact screw connector plugs, two Belden 9842 paired/screened cables, a generic four-core actuator cable, two drain-bond wires, earth stud and sleeve; trunk and fan-out layout |
| JB-1 | Twelve individually named WAGO field terminals and a generic enclosure |
| Field | Pt100 TT-101, loop-powered PT-101, fill FV-201 and vent VV-202 solenoids, fill-position switch ZS-201, isolation valve, regulator, 50 L tank and six tubes |

The spare second RTD circuit is wired through cabinet and harness to JB-1.
The tank already has its second well. `second_probe=true` installs TT-102 and
its field cable without reallocating existing hardware.

| Circuit | Cabinet connector / harness plug positions | JB-1 terminal | Beckhoff terminal points |
| --- | --- | --- | --- |
| TT-101 | X10 / X1: 1, 2 | X2.1, X2.2 | K2: 1, 2 |
| PT-101 | X10 / X1: 3, 4 | X2.3, X2.4 | K3: 2 (supply), 1 (input) |
| Fill coil | X11 / X2: 1, 2 | X2.5, X2.6 | K4: 1; K6: 1 (return) |
| Vent coil | X11 / X2: 3, 4 | X2.7, X2.8 | K4: 5; K6: 5 (return) |
| TT-102 reserve | X12 / X3: 1, 2 | X2.9, X2.10 | K2: 5, 6 |
| Fill feedback | X12 / X3: 3, 4 | X2.11, X2.12 | +24 V distribution; K5: 1 |

Each connector position maps to the same numbered core in its own cable.
Belden core IDs 1–4 mean WHBU, BUWH, WHOG, OGWH respectively; identify the
physical conductors by their stripe colours. Cabinet strip allocations are
explicit in `cabinet.star`, and differ from JB terminal numbering.

## Five-minute tour

1. Start in **Layout** at the root: CAB-1 and JB-1 appear as boxes joined
   by W-FIELD-1, with individual field cables reaching the instruments and
   valves. Select a harness run to inspect it; double-click to open its loom.
   This overview between the assemblies is an arrangement, not a measured
   installation layout; inside CAB-1 and JB-1 the layout is measured.
   In **Schematic**, follow TT-101 contact **1**. Open JB-1, W-FIELD-1,
   and CAB-1: the trace reaches K2 point **1**, crossing field cable W101,
   X2.1, harness W1, the mated connector, cabinet wire and terminal.
2. In CAB-1 choose **Layout**: the 500 × 440 mm mounting plate to scale,
   with its NS 35 rails, wiring ducts, end brackets and the three COMBICON
   wall connectors, every part at its datasheet size. Select K2's terminal
   points on its face, then open X10/X and inspect its mating and wire-entry
   faces. Select a rail or a bracket to see its part: mounting hardware is on
   the cabinet's bill and in no schematic. Switch back to Schematic;
   selection continues to refer to the same graph ports. JB-1's Layout is its
   one rail of field terminals.
3. In W-FIELD-1 choose **Layout**. Follow X1 contact **1** through S1,
   TRUNK and S4. Inspect W1 for pairs, shield, drain and cut length. The
   route totals 5000 mm; the baseline cut is 5500 mm.
4. At the root toggle Electrical and Fluidic independently. FV-201 and VV-202
   each remain one physical component with separate coil and process ports.
   Tubes join process ports; valves do not imply unconditional flow.
5. Browse **BOM** and **Validation**. Product links belong to the shared
   catalogue. Validation exposes incomplete engineering data instead of
   treating the example as a released assembly.

## Diff demonstrations

Each comparison uses the same immutable baseline and stable instance names.
Start with **Hide unchanged** off, then turn it on to focus the review.

| Open | Action and expected result |
| --- | --- |
| [Added probe](../../out/stand-showcase-added/index.html) | TT-102 and W105 are green. Select TT-102 contact 1 and follow the newly occupied spare circuit to K2 point 5. Existing TT-101 allocations stay intact. |
| [Removed feedback](../../out/stand-showcase-removed/index.html) | ZS-201 and W106 are red/dashed. Open removed W106 and select a contact: the trace says **previous build**. The previous wiring remains inspectable; it is not merged into the current graph. |
| [Revised stand](../../out/stand-showcase-revised/index.html) | Inspect CAB-1/W-V3: the vent output moves from K4 point 5 (channel 2) to point 2 (channel 3). Inspect W-FIELD-1/W1: cut length changes from 5500 to 6500 mm, while route dimensions stay unchanged. TK-100 changes from 50 to 100 L; compare its previous values and the BOM. |

The root configs are `second_probe`, `include_position`, and `larger_tank`.
Nested configs are `CAB-1.vent_channel=2|3` and `W-FIELD-1.longer=true|false`.
Use separate output directories when experimenting so the baseline remains
available for comparison.

## Scope and source data

The new [Phoenix catalogue](../../libraries/hardware/phoenix.star) selects
[1757035 MSTB socket-contact plugs](https://www.phoenixcontact.com/en-pc/products/printed-circuit-board-connector-mstb-25-4-st-508-1757035)
and [1786190 IC pin-contact counterparts](https://www.phoenixcontact.com/en-sg/products/pcb-plug-ic-25-4-st-508-1786190).
These are screw-terminated, free-hanging cable/cable connections inside the
cabinet, not bulkhead feedthroughs. Position labels 1–4 are assembly-applied;
the generated faces do not establish manufacturer orientation. The contact
records list only the selected conductor sizes within the documented ranges.

The baseline has no failed engineering findings. Missing connector insulation
limits, unrecorded drain-wire routes and cross-assembly route endpoints remain
**insufficient**. The flattened layout places W1–W3 at their flying-lead ends;
those placements do not add another piece of hardware. Screens bond to PE only
at the cabinet end through the two drain wires.

Field instruments, process equipment, enclosures, actuator cable and hook-up
wire are generic specifications. Supply is an external 24 V boundary. Fuse and
switch states, PLC logic, EtherCAT communication order, protective measures,
rail accessories, strain relief, and released installation geometry are outside
this example. Layout positions are drawing coordinates, not measurements.
The fuse holder deliberately separates its two potentials. See the
[hardware catalogue](../../libraries/hardware/README.md) for existing Beckhoff,
WAGO and Belden sources and the [authoring guide](../../docs/authoring.md) for
module conventions.
