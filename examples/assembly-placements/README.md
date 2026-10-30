# Reviewing detailed Assembly views

> **Status under kernel v2.** Where hardware sits is no longer part of the
> design. It is a file beside each sheet, the `*.layout.json` files in this
> directory, which the cabinet crate reads and the Assembly drawing shows.
> The walkthrough below works as written, with two differences from v1. A
> layout belongs to a sheet, so both instances of the board share
> `board.layout.json` and CAB-1 / PCB-1 shows the same placement as
> PCB-PLACED. And the completed and removed variants are no longer source
> configurations of the layout: the completed one is this directory with
> UNPLACED added to `cabinet.layout.json`.

Start with the [normal showcase](../../out/assembly-placements/index.html).
Choose **Assembly**, then use the arrow next to an instance in the tree to open
it. Clicking its name selects it for inspection. Double-clicking a placed body
also opens it. Use **Fit** if the sheet is outside the current viewport.

The first three steps below are the quickest review of the central interaction.
The remaining scopes exercise the different kinds of available and missing data.

| Where | Try | Expected result |
| --- | --- | --- |
| CAB-1 | Select contact **1** on X1's rotated face. | The inspector selects `plant/CAB-1/X1:1`; X1 and V1's coil contact share the followed potential, reported as 2 ports. |
| CAB-1 | Toggle Electrical off, then both domains off, then restore them. | Contact details and trace overlays disappear and return. Hardware stays in position, including V1's shared electrical/fluidic body and the neutral FRAME. The hidden trace stays selected. |
| CAB-1 / X1 | Open X1 with the tree arrow and switch Connectivity/Assembly. | The same four contacts remain available. The followed potential survives navigation and switching drawings. Tab to a face contact and press Enter or Space to check keyboard activation and retained focus. |
| CAB-1 | Inspect the missing-placement notice. | UNPLACED is real hardware with no recorded position. It stays reachable in the tree and Connectivity. No position or harness route is invented. |
| NESTED | Follow BANK/X1 contact 1, then open BANK and choose Connectivity. | Only BANK/X1 is placed in the cabinet; X2 is reported as unplaced. Both connectors appear in BANK's Connectivity and the same potential reaches X2. BANK itself is an ordinary module with no authored Assembly layout. |
| CAB-1 / PCB-1 | Open Assembly, then open P1. | The board has no layout and says so. P1 has a bound pad face; selecting a pad and switching to Connectivity follows that same graph port. |
| PCB-PLACED | Open Assembly and select a pad on the rotated P1. | Component placement is available, with an explicit notice that board pads, tracks and layers are not available. A component's pad face does not supply board geometry. |
| EMPTY | Open Assembly. | An explicitly empty Layout is available and empty, rather than missing. |
| CAB-1 / FRAME | Open Assembly, then Connectivity. | This leaf has no physical representation, so Assembly explains the absence. Connectivity still shows the neutral component. |

Also try dark appearance, a narrow window, and switching away and back after
zooming or panning. Each scope/view/domain combination retains its own viewport.
All generated HTML files are self-contained and can be opened offline.

## Complete and removed-layout comparisons

The [completed cabinet](../../out/assembly-placements-complete/index.html) adds
UNPLACED's position at the bottom of CAB-1. Open CAB-1 in Assembly: it now has
five placed objects and no missing-placement notice. The comparison changes
layout metadata only; the hardware and connectivity match the normal showcase.

The [removed cabinet](../../out/assembly-placements-removed/index.html) removes
CAB-1 from the current design and compares against the normal showcase. Keep
**Hide unchanged** off initially. Open the removed CAB-1 from the tree in
Assembly, then select X1 contact 1. Its old layout and old contacts remain
inspectable, and the trace status says **previous build**. Open the `plant`
breadcrumb: the current root has three placed objects, and a notice explains
why the previous trace has no overlay there. Return to CAB-1 to see it again.

These variants are source configurations, so comparison review needs no manual
JSON edits or temporary test files.

## Loom behavior

Open [the harness showcase](../../out/harnessing/index.html), enter
**SPLIT-HARNESS**, and choose **Assembly**. Select X1 contact **2** directly on
its face: W4 appears through S1 and S2, never S3. Disable Electrical: the
conductor overlay and contact highlights disappear, while the route envelopes,
breakout and placed hardware stay put. Restore Electrical and switch to
Connectivity and back to verify the same trace. DATA-LINK demonstrates a
harness without an authored layout.

For the earlier boundary and bundle work, open
[the branched harness](../../out/branched-harness/index.html) in Assembly at
the root. Select an endpoint contact, then select and open a harness route;
selection and drill-down preserve the followed potential.

## Rebuild the review files

Run from the repository root:

```sh
cargo build --locked --offline --manifest-path pathfinder/Cargo.toml -p pf-cli
pathfinder/target/debug/pf build examples/assembly-placements/plant.star -o out/assembly-placements
pathfinder/target/debug/pf build examples/assembly-placements/plant.star --config include_cabinet=false --against out/assembly-placements/design.json -o out/assembly-placements-removed
pathfinder/target/debug/pf build examples/harnessing/plant.star -o out/harnessing
pathfinder/target/debug/pf build examples/branched-harness/plant.star -o out/branched-harness
```

The normal cabinet needs no harness sections or harness checks. The completed
variant, which also places UNPLACED, was a source configuration under kernel
v1; its position is recorded in `cabinet.layout.json` for the layout crate.

## Coordinate and provider contract

The existing Layout format uses unscaled drawing coordinates. A placement's
`at` is its drawing centre; `(0, 0)` is the authored origin, positive x runs
right, positive y runs down, and rotation is clockwise in degrees. The viewer
adds a margin for display. Representation dimensions apply to the individual
component face; fitting that face into a drawing box does not establish scale
between objects. `Layout.units` still describes route dimensions only.

An authored Layout with sections or branch points uses the Loom provider.
Harness layouts also retain Loom when routing is incomplete. Other Layouts use
component placements, with omitted hardware reported as partial data. A leaf
with a usable physical representation shows that face; without one it retains
the Assembly missing-data state. Capability selection and placement membership
use the current snapshot, or the previous snapshot for a removed scope.

Board imports remain deferred. Component placements on a Board can use the
placement provider but do not supply board geometry. A future board provider
must bind component, pad, track and layer IDs, units, origin, orientation and
source revision to one snapshot before claiming to show a board layout.
Circuit edges cannot provide copper tracks. No import or layer controls are
exposed until that data can be displayed.
