# Pathfinder

A connectivity engine for hardware: a source of truth for what connects to
what, electrically and fluidically, with the path preserved. Designs are
written as Starlark sheets, evaluated into three kinds of record, and read
by a command-line tool and a self-contained interactive viewer.

The broader [design notes](../docs/pathfinder.md) cover future directions.
See [editing in Zed and authoring conventions](../docs/authoring.md) for the
project tasks and editor limitations, and the
[roadmap decision inventory](../work/README.md) for unfinished work.

## The kernel

The whole contract of the kernel is one page,
[docs/v2/kernel.md](../docs/v2/kernel.md): three records (instance, port,
net), four invariants, and two derivations (nodes and boundaries).
Everything else is an aspect a library owns, a derivation, or a consumer.
The reasoning is in the [decision log](../docs/v2/decisions.md).

| Crate | Holds |
| --- | --- |
| `pf-ir` | the three records, the invariants, nodes, boundaries, provenance, a diff |
| `pf-assemblies` | assembly kinds and domains as typed words, the shared aspect types, conductors, derived mates, the shape of a finding |
| `pf-eval` | the Starlark evaluator, emitting those records |
| `pf-harness` | a harness's formboard file: routes, routed lengths, the cut list and the connection table |
| `pf-cabinet` | a cabinet's, board's or skid's layout file: placements, rail fill, wire lengths |
| `pf-checks` | the requirement checks that need nothing but the design |
| `pf-wiring` | wiring by rule: the wires an assembly's policy derives from its potentials, held to the sheet's nodes and to a lock |
| `pf-cli` | `pf build` and the reports; writes the records, the layout files it read, and a `derived` section |

The layout crates and the check crate are optional layers. The kernel reads
none of what they own, and a design builds without them.

For a reader who knew the first kernel, this is what changed for an author:

| Before | Now |
| --- | --- |
| `links = [Contact("a", "b")]`, chained for more than two points | `nets = [["a", "b"]]`, one net of any number of pins |
| a link's `role` says it is a conductor | the instance says so: `ConductorType(...)`, or `Conductor(a = A, b = B)` in a module |
| a cable is one component with pins `A.1`, `B.1` | a cable is a module of core components `W1/1`, each with ends `a` and `b`; one wire is one component |
| `expose(...)` says where an io is reached | nothing: an io is what a module shows the outside, and where it is reached is derived from the ports on its net |
| `mate(x, "male")` | nothing: two faces on the same nets are a pair; a type states its face in its `mating` aspect |
| `Layout(...)` in the sheet | a formboard or layout file beside the sheet |
| `--overlay` | gone; a tool that derives a value writes it with its source recorded |
| a pinout disagreement or a wrong gender is an evaluation error | a finding, for a check engine that is separate, optional and not built yet |
| `x10 = io("x10", Field)` | the same, or `x10 = io(Field)`: a net, interface instance, io or config takes the name of the variable it is assigned to |
| `Cabinet()`, `Net`, `require()` are builtins | they are std, and every sheet starts with them through `@pf/prelude.star` |

`tests/conformance.rs` checks that every example and fixture produces the
nodes and boundaries frozen in `tests/conformance/`. The goldens were written
from a tree that produced the same nodes as the first kernel, after a small
table of port renames; regenerate them with `PF_UPDATE_GOLDEN=1` when a
design changes on purpose, and review the diff.

## Run

Install stable Rust using rustup, then run from this directory:

```sh
cargo test --workspace
cargo run -p pf-cli -- build --help
cargo run -p pf-cli -- build ../examples/stand-1/plant.star -o ../out/stand-1
cargo run -p pf-cli -- build ../examples/stand-1-configurable/plant.star -o ../out/stand-1-configurable
cargo run -p pf-cli -- build ../examples/stand-1-configurable/plant.star --config n_probes=2 --against ../out/stand-1-configurable/design.json -o ../out/stand-1-two
cargo run -p pf-cli -- check ../examples/stand-1/plant.star
cargo run -p pf-cli -- netlist ../out/stand-1/design.json --domain electrical
cargo run -p pf-cli -- bom ../out/stand-1/design.json
cargo run -p pf-cli -- connections ../out/stand-1/design.json
```

If Rust is installed but Cargo is not on your PATH, first run
`. "$HOME/.cargo/env"`. The stand build evaluates the source, validates its
graph, and writes `../out/stand-1/design.json` and `../out/stand-1/index.html`.
Open the generated HTML directly in a browser. It contains both its data and
JavaScript, the vendored layout engine, and its license text. It needs no
server, network access, or viewer build step.
`viewer/index.html` is an embedding template, not the generated page. The
viewer is `model.js` (graph operations), `ui.js` (DOM helpers), `schematic.js`
and `loom.js` (the two drawings), `inspector.js` (the selection panel), and
`app.js` (the shell that owns the state they all read).

## Stand example, reports, and watch

[`stand-1`](../examples/stand-1/README.md) contains the reduced GN2 process
stand, including valves with ports in both domains, six tubes, a cabinet,
a junction box, a field harness, and four short field cables. Both enclosures
land their wiring on terminal strips; the harness plugs into the cabinet and
arrives at the junction box as crimped lead ends. The default build has 75
instances, 156 ports, 141 nets, and 14 nodes.
The main design uses named circuits and literal pin maps. In the separate
[`stand-1-configurable`](../examples/stand-1-configurable/README.md) variant,
pass `--config n_probes=2` to add a probe,
its cable, two terminals in each strip, two crimped lead ends in the harness,
and two pins on the RTD card.
Those card channels are ordinary physical pins, without software bindings.

All commands except `watch` accept either a root `.star` file or a saved
`design.json`; saved graphs are validated and their nodes rederived. `check`
prints diagnostics to stderr and a success count to stdout; errors return
nonzero. `netlist` emits a JSON array of nodes with IDs, domains, nets, and
ports, including isolated nets. Its domain defaults to `electrical` and can
be `fluidic`. `bom` emits a JSON array of assembly groups with `items`, each
containing `part`, `quantity`, and `instances`. Each instance Part is counted
once under its nearest assembly, falling back to the root. Identical full
Part metadata groups together. Quantities count instances, not cable or tube
length. For items with an authored `length` in mm, the BOM also includes
`total_length`;
`cutlist` exports one length per physical component without multiplying by core
count or inventing manufacturing allowances. Where an assembly's layout routes
that component, the row also carries a `route`: the sections it runs through and
their total, as a quantity separate from the cut. Assembly attributes are metadata,
so purchased frames and enclosures in the example are explicit Components.

`--config NAME=JSON` overrides root config declarations. Use
`--config INSTANCE/PATH.NAME=JSON` for a root-relative nested instance, for
example `--config CAB-1.n_terminals=12`. Repeat for different names. Values must be JSON, e.g. `n_probes=2`,
`enabled=true`, or `'jacket="PUR"'`. Unknown names, duplicate overrides, and
type or allowed-value mismatches fail. Config overrides require Starlark
input. Config overrides take precedence over module call arguments and
are checked by the original declaration. Instance names with dots remain
literal; use slashes between nested instance names.
Embedders pass the same JSON keys and values through `EvaluateOptions.config`.
In the configurable variant, `--config n_probes=2 --config CAB-1.n_terminals=8` reports a
source-located allocation error because two probes need ten terminals.

```sh
cargo run -p pf-cli -- watch ../examples/stand-1/plant.star -o ../out/stand-1
# Open the http://127.0.0.1:8000/ it prints
```

Watch checks `.star` contents every 250 ms under the root source directory,
bundled `std/`, and declared shared-library directories. It also watches the
nearest `pathfinder.json` manifest, skipping `.git`, `target`, the output directory, and
symlinked directories. Output must differ from the source directory. New,
changed, and deleted sources trigger evaluation. Source errors print while
watch keeps running and retains the previous valid artifacts; Ctrl-C stops
it. HTTP(S) previews poll their sibling `design.json` once per second and
replace the displayed graph when it changes. They also read `build-status.json`:
while a build is running or failed, the last good graph remains visible with a
stale-build banner and its original check results. A successful rebuild clears
the banner. Unavailable build status is reported as unknown freshness; legacy
servers can still refresh the graph. Failed fetches retry and retain the previous view. Files opened directly from disk do not poll or fetch.
Artifact replacement uses a temporary file and rename to avoid partial JSON
reads.

Watch serves the output over HTTP itself, so the live viewer needs no second
tool. It binds `127.0.0.1:8000` by default; `--serve ADDR` takes an address or
a bare port (`--serve 9000`), `--serve 127.0.0.1:0` lets the operating system
choose one, and `--no-serve` rebuilds without serving. The bound URL is
printed when watch starts. A port that cannot be bound disables serving and
reports why, leaving the rebuild loop running. The server answers GET and HEAD
for plain file names in the output directory only — no subtrees, no traversal,
no caching — because the viewer needs `index.html`, `design.json`, and `build-status.json` and a
build directory is not a web root to explore.

## Browse and compare

Use **Appearance** in the header to switch between warm light and soft charcoal
palettes. Light is the default; the viewer remembers the choice when browser
storage is available. Electrical connections are teal and fluidic connections
amber. Selection uses a neutral fill. A followed potential takes its own colour
so it reads at a glance; during a comparison the change colours keep priority
and the highlight shows as extra weight instead. Change colors and their legend
appear only with a comparison baseline.

The left pane contains the instance tree and search by instance path, tag,
part number, or net name. Assemblies are bold. Use a chevron to expand a branch;
click a name to select the object in its containing drawing. Use the row's
**→** button to open a module's drawing, or double-click its diagram box;
use the breadcrumb to go up. Tree controls also work with Tab and Enter/Space.
Expanded branches persist during navigation and live updates within the open
viewer. **Viewing** identifies the current drawing; a filled row identifies
the selected object (or the owner of a selected port/net); selecting anything,
in the tree, the drawing, or search, reveals it and scrolls it into view.
Search results show their parent context and reveal the selected result; if **Hide unchanged** hid it, the filter clears to show it.
Selecting an object opens its physical type, authored purpose, its
documentation, parent, connection domains, IO, config, ports, Part, tag, and
properties. Ports are listed under **Electrical ports** and **Fluidic ports**,
so contacts in different domains are never read as one list.
Documentation is shown as authored paragraphs; objects without it
show no documentation section. The raw record sits behind **Technical
details**. When a comparison shows a record whose only difference is its
documentation, the details say so, because connectivity did not change. Ports and referenced nets are links
to their own details and derived nodes.

The centre shows the current module's children using vendored ELK layered
layout. Child modules and assemblies expose IO sockets. Wires, tubes and
cables, which are conductors or made only of them, become labelled lines; a bundle is labelled
with its interface and the number of conductors it carries. Electrical and
fluidic connections have different colours and the same weight — a domain is
not more important than the other, and weight is reserved for the followed
potential. The drawing carries no counters or status text of its own:
what a sheet contains is what it shows, and the bar under it stays empty unless
a layout is slow enough to notice or fails. Browse the sheet as you would any
drawing: scroll to zoom
about the pointer, drag with the right button to pan, and use Fit to bring the
whole sheet back into view. The left button stays free to select, and the +/−
buttons zoom about the centre. Scrollbars are hidden — the sheet still scrolls,
so revealing a selection and panning keep working, but nothing frames the
drawing that is not part of it. Large sheets can be wide; layout is automatic
and is not persisted.

Each box shows its name, its physical type, and an authored purpose when one
exists; the tooltip carries the full path. Types come from `Presentation(kind=)`, then
`Part(kind=)`, then the assembly kind, and otherwise state only `Module` or
`Component`. A wrapper module never inherits a child's type.

A drawing shows the wiring of the product it draws, conductor by conductor: one
line per wire, named after the circuit its contacts agree on. Connections are
bundled only where they leave a product, because that product's internals are
drawn on another sheet; a bundled line says how many conductors it carries and
which interface they belong to. Each io group of the drawn module gets its own
`to parent` box at the sheet edge, and contacts sit on the side facing whatever
they connect to, so the layout runs left to right.

A conductor is drawn as the line it is, whether it is one component or a
module such as a wire with ferrules. A cable, a module made only of
conductors, becomes a line where it links exactly two things. Other hardware
stays a box: a terminal has the same two pins and one net as a wire, and
remains a place where two named connections meet at one potential. `Presentation(draw=)` overrides that choice, and a
drawing never folds away everything it contains, so opening a cable still shows
the cable. An io group with nothing attached is not drawn.

Clicking a line selects the connection itself and follows its potential through
every module, assembly, and component that shares it; the inspector says how
many ports across how many objects are highlighted, and Escape clears it. The
details give the carrier and its documentation, both endpoints in context, the
interface when bundled, and a row per conductor with colour, gauge, length,
kind, and its nets. Double-click a folded connection, or use its **Open
connection drawing** action, to open the carrier's own drawing.

**Schematic**, **Layout**, **BOM**, and **Validation** are available at every scope.
Schematic shows logical IO and connections. Layout shows physical access
points and harness bundles in the parent scope, the authored loom of a harness,
or where the hardware of a cabinet, board or skid sits: at scale, with its
panel, rails and ducts, where the layout file is measured. Missing or partial layout data is explained in
the selected view. Switching views preserves physical selection and the followed
potential. Follow a pin in Schematic, then open the harness in Layout to
see its conductor through the authored route sections.

BOM rolls up recorded parts in the selected subtree, groups them under their
owning assemblies, and supports sorting, constituent inspection, comparison and
CSV export. Missing lengths remain unknown. See the
[BOM walkthrough](../examples/bom-review/README.md) for counting and filtering
rules.

**Validation** shows engineering findings for the selected scope and its subtree.
A check spanning two assemblies appears in each affected scope, once in their
common ancestor. The full-scope summary distinguishes failed, insufficient,
passed, not-applicable and no-recorded-coverage states. Domain, outcome and
Hide unchanged filters narrow the table, never the verdict; hidden unresolved
checks have a reveal action. Source/graph diagnostics are listed separately.

Selecting a finding opens its evidence and source in the inspector without
following a potential or changing scope. Locate/Open navigate explicitly;
previous-build subjects use the previous snapshot. Report sort/filter/scroll
state is stored separately for each report and scope. JSON export contains the
visible finding rows, full verdicts, diagnostics and freshness state. Comparisons
show new, changed, resolved and no-longer-recorded results: removal is not proof
that a check passed. See the [Validation walkthrough](../examples/validation-review/README.md).

A run of harness is neither a wire nor a net, so it is drawn as neither: an
envelope, hollow and heavy, is the bundle itself. It carries its own ID, any
label, and its authored dimension — or "length not authored", never a number
taken from the drawing. Conductors appear inside one only while one is being
followed, so the loom stays a picture of the harness rather than of every wire
at once. A breakout is a dashed ring, and it is the one thing on the sheet that
is not a component: the bundle divides there and the conductors do not.
Selecting it says so. A splice is a component with ports of its own and is
drawn as placed hardware, even when it sits inside the same breakout.

Selecting a run lists the cables in it, its conductors with their colours, and
its dimension. Selecting a cable, a wire, or a conductor anywhere gives a
**Route** section: the sections it runs through, the routed total, and the cut
length, named as two quantities. Neither is derived from the other.

Independent **Electrical** and **Fluidic** Domain toggles filter presentation.
Both may be on or off; physical context and unclassified BOM material remain
available with both off. The explicit Domain set persists across navigation and
view changes. Legacy `Presentation(lens=)` metadata seeds the initial selection only;
new documents without that hint start with both domains. Filtering preserves
graph connectivity, the followed potential, selection and comparison.

Components can attach vector drawings with `symbol=`, and modules with
`Presentation(symbol=)`. A mixed electrical/fluidic component has independent domain
representations inside one physical identity box when both domains are enabled
in Schematic. Enabling only one domain shows its representation without the
enclosing group.
Selecting either representation selects the same instance; following a potential
highlights only the domain it reaches. Domains without a usable drawing retain
labelled contacts, including inside a mixed component's group.

```python
load("@pf/symbols.star", "Valve", "Coil")
Component("FV", pins = {"a": Line(), "b": Line(), "A1": Net(), "A2": Net()},
    symbol = {"fluidic": Valve, "electrical": Coil})
```

The bundled library also provides the process line — `HandValve`, `Regulator`,
`Supply`, `Vent`, `Transmitter`, and `tank(wells)` — the signal side of a field
instrument — `LoopSource`, `Rtd`, `Well` — and the wiring path: `Terminal`,
`Ferrule`, and `connector(contacts, gender)`. Between them the stand example
draws every connected component as a symbol rather than a labelled box. These
are original illustrative drawings, with no claim of compliance with a
schematic notation standard. Projects can define and load
symbols from their own `.star` libraries:

```python
Contact = symbol("project.contact", size = (80, 40),
    draw = ["M 0 20 H 80", {"d": "M 30 10 H 50 V 30 H 30 Z", "fill": "surface"}],
    anchors = {"left": (0, 20), "right": (80, 20)})
Component("X", pins = ["p", "n"], symbol = Contact(left = "p", right = "n"))
```

`draw` accepts SVG path-data strings or dictionaries with `d` and optional
`fill` (`none`, `surface`, or `ink`). Geometry uses the symbol's coordinates;
colors come from the viewer palette. Put named anchors on the drawing border.
Calling a symbol binds anchors to real component pin names or module IO lead
names such as `face.p`; omitted bindings use the anchor's name. Symbols never
create hardware or continuity. Required definitions are stored once in the graph
and embedded in the offline viewer, without external asset requests.

A single symbol is the `default` representation. A dictionary can select
`electrical`, `fluidic`, or `overview`; a pure lens prefers its own entry, then
its domain, then `default`. Mixed components' overview groups their domain
representations. For example, `overview` can override a coil drawing that
`electrical` still uses on its own sheet. Modules with explicit domain drawings
can use the same grouping.

Malformed definitions, unknown anchor names, conflicting definitions of one
symbol name, and explicit bindings to nonexistent component pins produce source
errors. Missing definitions or unmatched visible contacts in a viewer input
fall back to a labelled box with an inspector explanation. Inside a group only
the affected domain falls back. Changing shared geometry marks its users as
changed in a comparison; removed objects retain their previous geometry.

Click a port, contact, or connection to highlight its derived node — one
click, no form to fill in. Contacts
on the potential turn colour, and a box whose descendants carry it is outlined
in the same colour. In Electrical, physical wires retain their insulation colours
inside a wider highlight outline; following a potential never changes layout.
Escape clears the highlight
and releases the followed connection. A highlight is kept when you navigate to
another assembly, so a potential can be read across the drawings it reaches.

### Physical views

A schematic symbol says where a connection reaches a drawing. A *representation*
says what one face of the real part looks like. `representation()` defines one,
and `ComponentType(representations = [...])` attaches it to a type, beside the
pins: every instance of a part looks the same, and only where it sits belongs
to an assembly.

```python
face = representation("hardware.X4.mating-face", kind = "mating-face",
    label = "Mating face", units = "mm", size = (10.6, 10.6),
    draw = ["M 0 0 L 10.6 0 L 10.6 10.6 L 0 10.6 Z"],
    regions = {"1": {"circle": (3.2, 3.2, 1.5)}, "2": {"circle": (7.4, 3.2, 1.5)}},
    landmarks = {"key": {"label": "Polarising key", "at": (5.3, 0.6)}},
    source = "authored 4.2 mm pitch layout; not a manufacturer drawing")
```

`kind` is one of `schematic`, `mating-face`, `wire-entry`, or `footprint`, and
records which face you are looking at. `units` must be `mm`: a drawing with no
stated unit cannot later be measured against a contact specified in one, so an
unknown unit is refused rather than assumed. A region is a `circle` (cx, cy, r)
or a `rect` (x, y, width, height) in those units, and its `contact` defaults to
the region's own ID.

A region binds to a **physical contact name**, never to a signal or a net. That
is what lets `connector_faces()` in `@pf/representations.star` emit a mating
face and a wire-entry face as mirror images of one grid: the shapes swap sides
because you are looking at opposite sides of one part, and contact 1 stays
contact 1 in both. Several regions may name one contact, and a view need not
show every contact a component has — the inspector reports how many it shows.

`terminal_face()` in the same module is the single-face case: a terminal block
has no mating side to mirror, so it is drawn as it is read. It takes the points
in reading order, because how a part numbers them is the part's claim and not
the grid's — a Beckhoff terminal numbers 1 to 4 down the left column and 5 to 8
down the right — and it takes the part's own outline, spreading the points
evenly inside it. The outline can be sourced when the layout is not, so the
view's `source` says which half of it came from a datasheet.

Both the evaluator and saved-graph validation reject a region bound to a contact
the component does not have, a region reaching outside the view, a duplicate
region or landmark ID, an unknown unit, and a view an instance names but the
graph does not carry. `landmarks` name the orientation features you look for on
the real part; they are marked on the drawing and named beneath it.

Geometry is stored inline in the graph, so a physical view needs no external
file and the exported viewer stays self-contained. Photo and 3D kinds arrive
with asset support. Clicking a contact region does exactly what clicking that
contact's schematic pin does, because both name one port; nothing about identity
lives in the artwork.

### Physical layout and the loom

A sheet says what is connected. Where the hardware sits is a file of its own
beside the sheet, in the format of the assembly it describes. It names
instances by path and can never create a connection.

A sheet built with `Harness()` has a **formboard**: `harness.star` has
`harness.formboard.json` beside it.

```json
{"assembly": "SPLIT-HARNESS", "units": "mm",
 "nodes": {
   "X1": {"instance": "X1", "at": [0, 150], "label": "Controller end"},
   "X2": {"instance": "X2", "at": [760, 60]},
   "B1": {"at": [420, 150], "label": "Breakout"}},
 "segments": {
   "S1": {"from": "X1", "to": "B1", "length": 600, "label": "Trunk"},
   "S2": {"from": "B1", "to": "X2", "length": 400}},
 "source": "authored flattened layout; the sheet is not to scale"}
```

A node with an `instance` is where that part of the harness sits; one
without is a breakout. **Node positions are drawing coordinates.** They order
the sheet, they are not measured, and nothing reads a length back out of
them. Every dimension is the `length` of a segment, in mm. A segment nobody
measured states none, and the checks report that.

**Routes are derived.** A conductor's two ends land on hardware, that
hardware sits at nodes, and the route is the shortest run of segments
between the two. A segment lists what it `carries` only to send something
another way on purpose; what is named in any segment takes exactly the
segments that name it. A cable is routed as one thing, cores, screen and
drain together. A node may place a cable or a wire itself, and its end that
lands on nothing inside the harness, a flying lead, is there.

A **breakout** is mechanical. The conductors leaving it are the conductors
that arrived, and none of them is joined to another; a conductor that
actually divides is a splice, which is a component with ports of its own.

| Check | What it asks |
| --- | --- |
| `route-membership` | Where does this cable or wire run? |
| `route-continuity` | For a route stated with `carries`: are those segments one unbroken run between its ends? |
| `route-length` | Does its cut length cover the run it has to make? |

An end on hardware the board does not place is reported as insufficient,
because nobody has said where it is. Two placed ends with no segments
between them fail. `route-length` fails a cut shorter than its route, and
where the cut is longer says how much is to spare. A harness with no
formboard file gets one insufficient finding. `pf cutlist` and
`pf connections` report the cut and the route side by side.

A sheet built with `Cabinet()`, `Board()` or `Skid()` has a **layout**.
Its sheet can describe it, as which rail each part goes on and in what
order, never as a coordinate:

```python
load("@pf/layout.star", "Gap", "LayoutPolicy", "Panel", "Rail", "Row")

ControlLayout = LayoutPolicy(rail = NS_35_7_5_PERF, duct = CD_40X60_CUS, end = CLIPFIX_35,
    gap = mm(10), clearance = mm(10), margin = mm(30), spare = 0.2)

Panel(
    Rail(Row(mains_strip), Gap(mm(10)), Row(supply, ends = None), Row(coupler, inputs, outputs, endcap)),
    Rail(Row(relays), Gap(mm(15)), Row(plus, minus)),
    plate = (mm(400), mm(520)))                   # optional
Cabinet(name = "CAB-RL", layout = ControlLayout)
```

`Panel` lists rails from the top and `Rail` one rail from the left. A `Row`
is parts standing together, closed by the policy's end bracket at the ends
it names (`both`, `left`, `right` or `None`) and by its family's end cover
where the type names one (`ComponentType(..., accessories = {"end-cover":
D_ST_2_5})`). A `Gap` inside a `Rail` is space along it, between `Rail`s
space between them; two rows with nothing between them keep the policy's
`gap`. `pf-cabinet` builds exactly what is described and derives only the
millimetres: positions along each rail from the parts' widths, each rail as
close under the duct above it as its tallest part allows, a duct above every
rail and below the last, and, with no `plate`, a plate as wide as the
longest rail with the policy's `spare` share free. A part the `Panel` leaves
out is listed unplaced, and the `panel` requirement reports it.

A layout can also be a file beside the sheet: `cabinet.star` has
`cabinet.layout.json`. A file wins over a `Panel`, as what someone pinned,
and the `panel` requirement checks that it puts the same parts on the same
rails in the same order.

```json
{"units": "mm",
 "panel": {"width": 400, "height": 520},
 "rails": {"R1": {"part": "@hardware/phoenix.star:NS_35_7_5_PERF", "at": [30, 130], "length": 340,
                  "holds": [{"part": "@hardware/phoenix.star:CLIPFIX_35"}, "X0.L", "X0.N",
                            {"part": "@hardware/phoenix.star:D_ST_2_5"}, {"gap": 10}, "G1", "K1", "K2",
                            {"part": "@hardware/phoenix.star:CLIPFIX_35", "name": "EB2"}]}},
 "ducts": {"D1": {"part": "@hardware/phoenix.star:CD_40X60_CUS", "from": [0, 30], "to": [400, 30]}},
 "placements": {"HMI": {"at": [200, 400], "rotation": 90}}}
```

A layout is a drawing or a measurement. Without `units` a placement is
`{"at": [x, y], "rotation": degrees}` and only orders a drawing; nothing is
computed from it. With `"units": "mm"` it is the mounting plate as built: x
runs right and y down from the plate's top left corner. A rail runs right
from `at`, the left end of its centre line, and lists what it `holds` in the
order it is snapped on: an instance by its path, a `{"gap": mm}`, or a
`{"part": ...}` that is mounting hardware and nothing else, an end bracket or
an end cover, named `name` or else by its rail and place (`R1.1`). Nothing on
a rail is given an offset: each part starts where the one before it ends,
from its part's `width`. A part off any rail is placed at its centre. Every
part is drawn and checked at the size its `part` aspect states: `width`
along the rail, `height` on the panel, `depth` off it; a rail's and a duct's
`width` is across its run. Placing a module places what it contains. A part
whose every pin is joined by mounting, a plug-in bridge or a jumper bar, is
placed where the parts it is fitted into are. Hardware a layout does not
mention is listed as unplaced; no position is invented.

Rails, ducts, brackets and covers have no connectivity, so they are not
instances: each is a part record a library defines, and the layout names it
as a `load()` path and an exported name, `"@hardware/phoenix.star:CLIPFIX_35"`,
resolved from the sheet beside it as a `load()` there would be. They are on
the bill of the layout's assembly, rails and ducts by cut length and each
bracket with where it sits, and the Layout view draws them.

| Check | What it asks |
| --- | --- |
| `rail-fill` | Does every part on the rail state a width, and does what it holds end on the rail? |
| `panel-fit` | Is everything on the plate, and does nothing overlap: a part another part, a duct, or a rail it is not on? A part with no stated height leaves it insufficient. |
| `wire-length` | Does a wire's stated length cover the way between the two placed parts it joins: straight along a rail the two share, through the nearest duct otherwise? |

A wire the sheet gives no length takes the estimate as its `length`, with
provenance `derived` by `pf-cabinet`, which the inspector shows. An authored
length always stands; it is the constraint the estimate is held against.

Both kinds of file belong to the sheet, so every instance of the sheet is
read against the same one, and one file serves every configuration of it:
an instance the file names that this build does not contain is a warning
with the file's name. A file that does not read, an unknown field or a unit
other than mm, fails the build. The files a build read are kept in its
`design.json` under `layouts`, so a saved build derives the same answers.

### Requirements

A requirement is a stated constraint, and it is a check, not an invariant:

```python
require("max-length", at = [W101, W102], limit = mm(5000))
require("isolated", at = [temperature.p, coil.out])
require("voltage-drop", at = W103, max_percent = 3)
```

`require(check, at, **params)` stores the constraint in the module's
`requirements` aspect; `at` takes components, modules, ports, port groups or
nets. Each build reports one finding per requirement. `pf-checks` verifies
`connected` and `isolated` (ports or nets, read off the derived nodes) and
`max-length` (instances whose `length` is in mm, whoever supplied it). Any
other check is reported `insufficient` with the message that nothing
implements it, so a requirement can never read as met by default.

### Specification records and findings

`@pf/specs.star` records what a manufacturer states, in the units it states
it. `Mating()` is the `mating` aspect of a connector type, and
`ContactSpec()` describes one contact's accepted wire.

```python
Mating(face = ["face.1", "face.2", "face.3", "face.4"],
    family = "demo-4", role = "plug", key = "A",
    cavities = ["1", "2", "3", "4"],
    mates_with = [face_id("demo-4", "receptacle", "A")],
    correspondence = {"1": "1", "2": "2", "3": "3", "4": "4"},
    contacts = {"1": ContactSpec(role = "pin",
        accepts = [mm2(0.5), mm2(0.75)], insulation = (mm(1.3), mm(2.1)))})
```

A face identity is `family/role/key`. Which pin a wire is crimped to needs no
record of its own: the contact's net joins its face pin to the pin a wire
lands on. Two connectors whose faces sit on the same nets are a mated pair,
and a build derives those pairs. Whether a pair is stated to mate and whether
a wire fits its contact are findings of a manufacturing check that is
separate, optional and not built yet ([checks](../docs/v2/checks.md)); the
records are stored so that it can be.

Every check engine answers in one shape, a finding: which check, about what,
with what outcome, and why. A build collects them into `derived.findings`;
`pf findings SOURCE` prints them as JSON. Findings are rebuilt on every
build, never authored. Each reports one of four outcomes:

| Outcome | Meaning |
| --- | --- |
| `pass` | The rule applied and was satisfied |
| `fail` | The rule applied and was not satisfied |
| `insufficient` | The rule could not be applied: a record is missing |
| `not-applicable` | There is nothing here for the rule to judge |

**A rule that could not be applied has not been passed.** `pf check` reports
"not validated: some checks could not conclude" whenever anything is
insufficient, however many checks passed, and never prints a green summary
in that case. Nothing here fails a build: an incomplete design stays
explorable.

Every finding's `subjects` list the instances, ports and nets it is about,
and the inspector renders those as links, so a finding is a way into the
hardware rather than a line of text about it.

The Electrical lens paints conductor links with their declared
`colour`: BK, WH, BN, RD, OG, YE, GN, BU, VT, GY, PK, TQ, SR, or SN.
Concatenated codes such as `WHBU` (or `WH/BU`) show base and stripe colours in
order; up to three colours are supported, and stripe order is part of a
colour's identity. `@pf/colours.star` holds both the code table and the
`colour(code)` check that new definitions go through, so a code the drawing
cannot paint fails at the source instead of arriving as an unexplained grey
line. Unspecified colours and folded multi-conductor connections use neutral
grey, with explanations in connection details. A connection with no authored
conductor behind it is not a wire at all: it draws as a thin dashed hairline,
listed in the legend as "No conductor authored". Termination
stubs inherit colour only from one unambiguous adjacent conductor; colour is
never propagated through a whole potential. Schematic paints wire colours
when Electrical is shown on its own; each conductor is one plain line in its
insulation colour, shaded per theme so each holds about 3:1 against the sheet
(white is a warm light grey on the light theme, black a dark grey on the dark
one; the swatch in connection details keeps the true colour). In the
combined-domain display every electrical connection uses the electrical domain
colour, so it reads against the fluidic lines. Following, selection and
comparison recolour a wire the way they recolour any connection.

A code names one conductor; a *scheme* names an order. `din47100(n)` returns
the first `n` core colours of DIN 47100, transcribed from a cited source and
capped at the rows that were actually transcribed. `fixture_core_colours(n)`
is the old repeating ten-colour palette for fixtures and is not a standard;
`iec_pair_colours` remains as an alias for it, under a name it never earned.
A scheme decides nothing about a pinout, and a manufacturer's own construction
always takes precedence over one.

The node is the whole potential: every net joined through the nets
components declare inside themselves, with its branches. A component never
joins its own ports unless it declares a net that does, so a closed valve is
two potentials, not one. The stand's `plant/TT-101:1` reaches the RTD card
through probe cable, junction-box terminal, harness core, crimped lead end,
harness connector, cabinet connector, and cabinet terminal.

The viewer answers what is connected to what and what changed; it deliberately
stops there. Ordered path finding between two chosen ports, and anything else
that needs a workflow of its own, belongs in a tool built on `design.json`
rather than in this lens on it. That is what the published design is for: the
records and everything derived from them are all there, and nothing here is
privileged over what another tool can compute from the same file.

`pf build ... --against previous.json` embeds the validated previous graph
alongside the new one. Added records are green, removed records red/dashed,
and changed records amber; the labels and record details also identify the
state. **Hide unchanged** keeps changed records and their necessary ancestor
or endpoint context. The previous values of changed records are available in
details. Removed instances and ports remain navigable, and clicking one
follows its wiring in the build that still has it — the highlight says which.
Connections from different snapshots are never joined. New builds must have
the same root instance as the comparison baseline.

The baseline is read before either output artifact is replaced, so this works:

```sh
cargo run -p pf-cli -- build ../examples/stand-1-configurable/plant.star -o ../out/demo
cargo run -p pf-cli -- build ../examples/stand-1-configurable/plant.star --config n_probes=2 --against ../out/demo/design.json -o ../out/demo
```

`watch --against` keeps the baseline fixed for the watch session, including
when it points at the output file. HTTP polling preserves the open module,
search, and comparison filter. A highlight clears on live rebuild to avoid
showing stale wiring.

## The Starlark surface

The evaluator uses [starlark-rust](https://docs.rs/starlark/0.14.2/starlark/)
with the standard dialect. Its own globals are few:

| Builtin | Meaning |
|---|---|
| `net(domain)` | The nets of one domain, as a type and as a constructor. Std calls `net("electrical")` `Net` and `net("fluidic")` `Line` |
| `Component(name, *, pins, nets=None, type=None, attributes=None, aspects=None, pin_aliases=None)` | Declare a leaf component and return its ports |
| `Module(path)(name, **arguments)` | Evaluate a sheet under a new child instance |
| `io(type, *, optional=False)` or `io(name, type, ...)` | Declare what this module shows the outside, and return its handle |
| `config(type, *, default=..., allowed=...)` or `config(name, type, ...)` | Resolve and validate a module parameter |
| `interface(**fields)` | Define an interface type, with connection fields and optional metadata |
| `array(type, n)` | Define a fixed-length array of connections |
| `conforms(value, type)` | Whether a value is a connection of `type`, as `io()` checks its argument |
| `aspect(name, value, *, append=False)` | State an aspect of the module being evaluated; a net, port, component or module in the value is written as its id |
| `NotConnected()` | Mark a pin left open on purpose |
| `check(condition, message)`, `error(message)`, `warn(message)` | Stop the evaluation, or report and carry on |
| `mm(value)`, `mm2(value)`, `awg(value)`, `bar(value)`, `DN(value)` | Create an immutable value with `value` and `unit` fields |

Everything else an author calls is the standard library. `@pf/prelude.star`
gives every sheet the names it would otherwise load on its first line:
`Net`, `Line`, `Board`, `Cabinet`, `Harness`, `Skid`, `Conductor`,
`Presentation`, `require` and `Part`.

```python
source = Component("X1", pins = {"positive": None, "return": None})
sink = Component("X2", pins = {"1": None, "2": None})
Component("W1",
    pins = {"a": source.positive, "b": sink["1"]},
    nets = [["a", "b"]],
    type = {"name": "demo.Wire", "doc": "A wire."},
    attributes = {"gauge": mm2(0.5)},
    aspects = {"part": Part(kind = "wire"), "conductor": {"a": "a", "b": "b"}})
```

`pins` is a dictionary of pin name to what the pin is on: a net, a port, or
`None` for a pin given nothing, which gets a net of its own named after the
component and the pin. Use a `Line` for a fluidic pin. `NotConnected()`
gives the same net and records that nobody forgot it.

`component.pin` and `component["pin"]` return the same **port**: one contact
of that component, with `.net`, `.domain`, `.name` and `.component`. A port
is accepted wherever a net is, because a connection is made at a contact, so
`pins = {"a": source.positive}` puts W1's `a` on the net X1's `positive` is
on. Two ports compare equal only when they are the same contact; compare
`.net` to ask whether two contacts are connected. Pins sharing a dotted
prefix form a group: `connector.face` holds `face.1`, `face.2`, … keyed by
what follows the dot.

A component's own `nets` are the junctions inside the part, in its
as-shipped state: each a list of the pins it joins, two or more. A terminal
with two points is one net of two pins and a jumper bar one net of five.
There is nothing between components but nets a module owns, so a wire is a
component too. What makes a wire a line in a drawing and a row in a
connection table, where a terminal with the same two pins is a box, is that
it says it is a conductor: the `conductor` aspect names its two ends. An
instance that claims one and does not join its ends fails the build. Write
`ConductorType(...)` for a wire, a core or a tube, and
`Conductor(a = A, b = B)` in a module that is one, such as a wire with a
ferrule on each end. A cable carries several circuits and is not a
conductor; it is a module of them.

A net, an interface instance, an io and a config take the name of the
top-level variable they are assigned to, `pe = Net()`, or an explicit name,
`Net("pe")`. A net made inside a function or a loop takes an explicit name,
and a net nothing names is an error. Names compose from the declaration
that made them: a cabinet's io `x10` of an interface with a field `loop_p`
is the net `plant/net:CAB-1.x10.loop_p`, owned by the module that
instantiated the cabinet. Only authored text is escaped: a dot or percent
sign inside a name the author wrote becomes `%2E` or `%25` in the id, so two
different names cannot collide, and the net's name reads back the way it was
written. `Net(["X1.N5", "1"])` takes the parts as a list and joins them.

Quantities serialize as `{"value": 2500, "unit": "mm"}`. They support
equality and field access, without dimensional arithmetic or conversion.
Attributes and aspects capture JSON data at declaration time, including
nested quantities. Dictionary keys must be strings and numbers must be
finite. Cycles or nesting beyond 64 levels are rejected.

Functions, comprehensions, lists, dictionaries, and standard Starlark
builtins work in sheets and loaded helpers. Evaluation errors include their
source file and span, and report a failure inside a library at the line of
the sheet that made the call. An aspect its owner refuses once the whole
design exists is reported on the line that stated it. A failed evaluation
leaves previous build artifacts intact.

`pf_eval::evaluate(path)` reads a file; `evaluate_source(filename, source)`
supports in-memory callers with dependencies resolved relative to that
filename. Both return an `Evaluation`: the canonical `Design`, the warnings
its sheets raised, and the file each module type came from. The root
instance name comes from the file stem. A module's type is its sheet's path
relative to the project root, or starts with `@pf/` for standard modules.

## Modules, interfaces, and assemblies

Each `Module(path)` call evaluates in a fresh Starlark environment. Values
passed as config and config defaults are copied into the new environment;
mutable lists and dictionaries are not shared between instances. The
returned handle exposes the module's io as `instance.x` or `instance["x"]`.

For example, `endpoint.star` can contain:

```python
n = config(int, default = 2)
x = io(array(Net, n))
Component("X", pins = {str(i): x[i] for i in range(n)})
Board()
```

Its parent can instantiate and connect two copies:

```python
Endpoint = Module("endpoint.star")
a = Endpoint(name = "A", n = 2)
Endpoint(name = "B", n = 2, x = a.x)
Skid()
```

**An io is what a module shows the outside.** Nothing inside a module is
visible from above it unless the module declares an io for it, and a net
that only joins things inside is a plain net or interface instance, not an
io. An io the parent passes is the parent's net; one nobody passed gets a
net the parent owns. Supplied io is checked against its declared type at
the call. Unknown argument names and duplicate declarations are errors.
Where an io is reached is derived: the ports on its net inside the module
and the ports on it outside. That is the module's boundary, and the Layout
drawing shows one way in per io.

`io` and `config` are direct top-level assignments; declaring them inside
functions, loops, or comprehensions is not supported. Config accepts `str`,
`int`, `float`, `bool`, `list`, `dict`, the quantity types (including
`awg`), `Part`, and `Interface` for a generic interface parameter. `allowed`
is an optional list; `None` is accepted when the default or allowed list
permits it.

`load()` imports functions, types, and values. A loaded file may define a
`Module(...)` factory, but cannot instantiate hardware at load time. Helpers
called from a sheet record their components under the calling instance.
Relative `Module(...)` paths resolve at the factory's source location. A
loaded file is evaluated once per build.

Paths resolve as follows:

| Syntax | Base directory |
|---|---|
| `parts/Probe.star` | Directory of the file declaring the load or factory |
| `//lib/interfaces.star` | Root input file's directory |
| `@pf/generics.star` | This checkout's `std/` directory |
| `@hardware/electrical.star` | Named library in the nearest `pathfinder.json` |

Dependency cycles and paths escaping the project and standard roots are
rejected. Embedders can override both roots using
`evaluate_with_options(path, &EvaluateOptions { ... })`.

An interface is a nominal type: two separate definitions with the same
fields are distinct types. A shared type should live in a loaded library:

```python
Rtd2Wire = interface(p = Net, n = Net)
Mixed = interface(rtd = Rtd2Wire, channels = array(Net, 2), process = Line)
```

`rtd = Rtd2Wire()` or `Rtd2Wire("RTD")` creates fresh nets, one per field,
named after the instance. `Rtd2Wire(p = some_net, n = other_net)` is a view
over existing nets, and omitted fields receive fresh ones. Field access
works as `bundle.p` or `bundle["p"]`; array values use normal list indexing
and slicing. `ITF.fields` preserves field declaration order. Non-type fields
are interface metadata, available through attributes such as
`ITF.cable.gauge`. An interface is authoring only: in the records each field
is its own net.

A module's leading string literal is its documentation, exactly as in
Starlark and Python, and every instance of that sheet carries it through its
type. A component is documented on its type, with `ComponentType(doc = ...)`.
Nothing else becomes documentation: not comments, not a string further down
the file, and not a loaded library's own docstring. Continuation lines lose
their common indentation; blank lines separate paragraphs. An empty `doc` is
an error. Documentation describes the definition, so repeated instances
share it; per-instance wording belongs in `purpose`, which can be computed
from config.

`Board()`, `Cabinet()`, `Harness()` and `Skid()` say that the module is
built as one physical unit of that kind. That is its `assembly` aspect, and
it decides which layout file lies beside its sheet and where its parts are
counted in the BOM.

`Presentation` records how a module is presented, not what it is made of. It
creates no ports, nets, or parts, and stores its fields as the instance's
`presentation` aspect. A component type's `purpose =` sets the same aspect
on each of its instances:

```python
Presentation(kind = "terminal strip", purpose = "field landing", lens = "electrical")
```

Each field is optional, but a call needs at least one. Blank values, an
unknown lens or draw mode, and use during `load()` are errors. `lens`
accepts `overview`, `electrical`, or `fluidic`. `draw` accepts `box` or
`connection` and overrides how a parent drawing shows the instance, which is
how a set of crimped lead ends stays a place.

## Shared component definitions

The low-level `Component` primitive is available, but project sheets should
import reusable definitions from a library. A nearby `pathfinder.json` can
map shared names to local directories, relative to the manifest:

```json
{"libraries": {"hardware": "libraries/hardware"}}
```

The evaluator searches ancestors of the root source for the nearest
manifest. `load("@hardware/electrical.star", "SpringTerminal")` then works
from sibling projects. Relative imports within a library resolve there; `//`
still means the root input project's directory. No remote fetching occurs.
Embedders can set `EvaluateOptions.libraries` to supply or override named
roots. `pf` is reserved. Watch includes the manifest and configured
libraries; edits rebuild dependents.

```python
# In the shared library, declare the type once.
load("@pf/components.star", "ComponentType", "ConductorType", "Attribute", "Pin")
Terminal = ComponentType("company.Terminal", pins = {
    "a": Pin("1", Net),
    "b": Pin("2", Net),
},
    attributes = {"rating": Attribute(int, required = True),
                  "finish": Attribute(str, default = "tin", allowed = ["tin", "silver"])},
    part = Part(kind = "terminal", width = mm(5.2)),
    datasheet = "https://example.com/terminal.pdf",
    nets = [["1", "2"]], doc = "A two-entry through-terminal.")
Wire = ConductorType("company.Wire",
    attributes = {"length": Attribute(mm), "colour": Attribute(str, default = "RD")},
    part = Part(kind = "wire"))
# In a sheet, import them and instantiate.
x = Terminal("X1", a = supply, rating = 24)
Wire("W1", a = x.b, b = load_net, length = mm(250))
```

`Pin(physical, domain, required = False, optional = False, doc = "")` binds
a named parameter to a physical marking. Here `a =` and `x.a` refer to
contact `1`; `x["1"]` is the same port. A declaration such as `"well": Line`
is shorthand when the parameter and the marking are identical. Parameters
must be valid identifiers and cannot collide with attributes or constructor
metadata. Nets, symbols, mating definitions and the exported records keep
the physical markings; aliases do not create extra ports or change their
identities.

The physical form `pins = {"1": supply, "2": load_net}` remains supported.
Supplying the same contact through both forms is an error. An omitted pin
gets a net of its own, reachable through the returned handle.
`required = True` requires a connection at construction; `optional = True`
says the pin may be left open without anyone having forgotten it.

The constructor rejects unknown parameters, wrong types, missing required
values, disallowed values, unknown pins, and pin-domain mismatches.
`Attribute` supports scalar and quantity types, plus lists and dictionaries;
nested container contents are not schema-checked. Optional fields can be
omitted, but explicitly passing `None` is rejected.

A type is written once to the design's `types` table, whatever number of
instances reference it: its pins, its own nets, its attribute schema, its
datasheet, its documentation, and its drawings. `name`, `pins`, `tag`, and
`purpose` are common instance inputs. `part`, `mating`, `model` and `device`
are the aspects of those names, and `aspects` carries a library's own, under
namespaced keys such as `acme.cooling`. `part_attributes` maps declared
attributes into the part for correct BOM grouping. A `width` in the part is
how much rail it takes in a cabinet layout.

`ConductorType` is `ComponentType` for a conductor: it declares the two ends
`a` and `b`, the net between them and the `conductor` aspect together, so
the three cannot disagree. `domain = Line` makes it a tube.

`CableType` and `Core` in `@pf/harness.star` define a cable product: its
numbered cores, colours, gauges, twist groups, screens and drains. A cable
of several conductors is a module with one component per core, screen and
drain; a cable of one core is a wire, one component with ends `a` and `b`.
`pin_names = {"a1": "A.1", "b1": "B.1"}` gives a conductor end a parameter,
so a sheet writes `a1 = ...`. `awg(0..40)` records AWG directly; no AWG to
mm² conversion is performed. Pair membership creates no continuity. A screen
and its drain are one potential at each end, and the cable exposes it once.
See the [harness showcase](../examples/harnessing/README.md) and the
[WireViz comparison](../work/wireviz-coverage.md) for examples and
limitations.

## Physical allocations

`Component(pins = {"A1": signal})` separates a physical pin designation from
the net it is on. Module io describes logical interfaces. The viewer
resolves a module contact to descendant ports on the same net and shows the
physical pin designation when that endpoint is unique. Net names appear on
wires. The detail view provides a linked Pin / Net table grouped by
component. Drawing anchor numbers never allocate hardware pins.

The generic connector and cable are loaded with
`load("@pf/generics.star", "Connector", "Cable")`. A connector is one
component whose pins are grouped by side, `face.*` and `back.*`, with one
net per contact. It accepts `pinout`, a dictionary from every interface
field to its physical contact designation:

```python
Connector(name = "J1", ITF = Signals, face = mating, back = internal,
    gender = "female", pinout = {"enable": "7", "return_": "2"})
```

Its pins become `face.7`, `back.7`, `face.2`, and `back.2`. Missing fields
and duplicate designations are errors. Two connectors whose faces sit on the
same nets are a mated pair; whether their pinouts and genders agree is a
finding for the manufacturing check, not an evaluation error.

A cable is a module with one core per interface field, from end `A` to end
`B`. It accepts `core_map` with the same field-to-designation shape and
requires `core_colours` keyed by physical core id when allocated:

```python
Cable(name = "W1", ITF = Signals, A = source, B = destination,
    core_map = {"enable": "7", "return_": "2"},
    core_colours = {"7": "GN", "2": "BN"}, length = mm(1200))
```

Each core is a component, `W1/7`, with `colour`, `gauge`, `length` and,
when allocated, `circuit`. Without allocation, a `colours` list is taken in
interface field order; with neither, the generic cable takes its core order
from DIN 47100 and records `colour_scheme` in its part, so the inspector can
say where the colours came from. Assignments are explicit design data, not
manufacturer validation.

`pf lock SOURCE` writes, beside each sheet whose assemblies a wiring policy
wired, a `.wiring.lock.json`: every derived wire by its two end points, with
its name, colour and gauge. Later builds keep those names, points and values
as input and report each difference the rule now makes as a `wiring-lock`
finding. `--input FILE` on any command supplies attribute values from
outside the source, `{"source": ..., "values": {PATH: {NAME: VALUE}}}`;
see [kernel.md](../docs/v2/kernel.md#attributes).

`pf connections SOURCE` emits JSON with `connections` and `conductors`.
`connections` is what has to be joined: each electrical net between parts,
its circuit name, the ports on it, and a status of `point_to_point`,
`unconnected`, or `junction_requires_routing`. `conductors` is what joins
them: one row per conductor, `from` what one end lands on `to` what the
other does, with its attributes and, where a formboard places it, its
`route`. A conductor inside another, the wire inside a wire with ferrules,
is not a row of its own. The report never expands a potential into invented
wire runs or chooses an order for branches.

## The records

```rust
use pf_ir::{Design, Instance, InstanceKind, Net, Port};

let mut design = Design::new("plant");
design.instances.push(Instance::new("plant/W1", Some("plant"), InstanceKind::Component));
for (pin, on) in [("a", "supply"), ("b", "load")] {
    let net = format!("plant/net:{on}");
    design.nets.push(Net { id: net.clone(), owner: "plant".into(), domain: "electrical".into(),
        name: on.into(), ports: vec![], when: None });
    design.ports.push(Port { id: format!("plant/W1:{pin}"), instance: "plant/W1".into(),
        name: pin.into(), domain: "electrical".into(), net });
}
design.nets.push(Net { id: "plant/W1/net:a".into(), owner: "plant/W1".into(), domain: "electrical".into(),
    name: "a".into(), ports: vec!["plant/W1:a".into(), "plant/W1:b".into()], when: None });
design.validate()?;
let derived = design.derive()?;
assert_eq!(derived.nodes.len(), 1);
# Ok::<(), pf_ir::IrError>(())
```

A `Design` is plain public records: `instances`, `ports`, `nets`, and a
`types` table the kernel stores unread. `validate()` checks the four
invariants. `derive()` validates and returns the two derivations every
consumer shares: `nodes`, ports joined transitively through nets, and
`boundaries`, the ports inside and outside each io field of each module.
`index()` gives instances by path, built once. `diff(&before, &after)`
compares two designs, producing added, removed, and changed ids separately
for instances, ports and nets. `Instance::derive` is how a tool writes a
value nobody authored, with itself recorded as the source.

Ids are opaque to consumers:

| Record | Id rule |
|---|---|
| Instance | `parent/local-name` |
| Port | `instance:pin-name` |
| Net | `owner/net:name`, where the owner is a module, or a component for a net of its own |
| Node | `node:` followed by one of its member nets' ids, chosen the same way on every build |

Local names cannot contain `/`, `:`, `#`, or control characters. Adding an
unrelated node does not rename existing nodes; merging or splitting one can
change its id. A component's ports are joined only by a net it declares, so
a closed valve is two potentials, not one.

A `design.json` is those records, the layout files the build read under
`layouts`, and a `derived` section: nodes, boundaries, conductors, mates,
arrangements, harnesses, findings and diagnostics. `derived` is recomputed
on every build and ignored when a saved design is loaded, so it can never
become input that contradicts the records it came from. A design written by
the first kernel is refused with a message to rebuild it from its source.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
node --test viewer/model.test.mjs # no npm dependencies required
npm ci --ignore-scripts --prefix viewer
(cd viewer && npx playwright install chromium)
cargo build --locked -p pf-cli
node --test viewer/app.test.mjs # headless Chromium, Node.js 22 in CI
```

The kernel's tests build designs by hand: each invariant, nodes through
nets of several pins, boundaries with several ports inside, the diff, and a
tool's derived values. The assemblies, harness, cabinet and checks crates
are tested the same way, over hand-built records. CLI tests exercise
generated artifacts, HTML escaping, argument parsing, source errors, layout
files, and preservation of previous output after evaluation fails. Evaluator
tests cover components and their nets, quantities, aspects, port handles,
naming by assignment, stable net ids, and invalid declarations with source
locations. Module tests cover fresh instance and config state, load
resolution, shared types, arrays, assemblies, conductors, derived mates, and
the fourteen-port acceptance fixture.

Phase 4 tests cover root config typing and isolation, the one-to-two probe
expansion with preserved existing nodes, BOM counts and assembly ownership,
domain-filtered netlists, validation of saved JSON, watch recovery after
missing, invalid, and deleted dependencies, and the watch server's responses,
traversal refusals, and republished graph. Viewer tests now run in headless Chromium against generated artifacts,
covering offline rendering, navigation, zoom and pan gestures, highlighting
without reflow, search,
added/removed records, changes-only navigation, HTTP recovery and refresh,
authored HTML remaining inert text, and the loom: one pin followed through a
split harness, a selection surviving the change of drawing, a breakout told
apart from a splice, and the cut and route lengths read as two numbers. `PF_BIN` and `PF_BROWSER` can select
an existing CLI binary and Chromium executable for the browser tests.

For a component-by-component visual review, build a viewer and run from the
repository root:

```sh
node pathfinder/viewer/visual-review.mjs out/stand-1 out/component-review
```

Open `out/component-review/index.html` for native-size component galleries and
complete drawings from every module and applicable domain, plus captures of
Schematic, Layout, BOM and Validation at every module scope in light and
dark themes. Empty/unavailable views remain in the gallery. The capture script
requires the same Playwright/Chromium setup as the browser tests and accepts
`PF_BROWSER` for the Chromium executable. Its inventory records each view,
scope, theme and provider; rendering errors produce a failing exit status. See the
[archived component review](../work/archive/viewer-component-review.md) for the
2026-09-07 findings and corrections.

The canonical default graph is checked against `tests/fixtures/stand-1.json`.
If an intentional graph change breaks the golden test, build to a temporary
output, review the graph delta, and then replace the golden JSON explicitly.
CI never regenerates it; `PF_UPDATE_GOLDEN=1` writes it locally. Rejection
fixtures under `tests/fixtures/reject/` cover incompatible interfaces, nets
that cross domains, connector interface failures, unknown arguments, missing
config, and representation bindings, geometry and units; the other evaluator
tests cover the remaining declaration and resolver errors. Software
channels, current and gauge, fluid pressure and medium, and device address
rules from the design notes remain outside this implementation.

See [third-party notices](viewer/THIRD_PARTY.md) for the pinned layout library,
source archive, checksum, and license. Browser test dependencies are locked
and are not runtime or build dependencies of the generated viewer.
