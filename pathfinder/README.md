# Pathfinder

Implementation of [the v0 plan](../work/archive/plan.md). Phases 0–6 are complete:
the Rust evaluator and graph IR, CLI reports and watch, the executable
`stand-1` example, and a self-contained interactive viewer with assembly
navigation, connection tracing, search, and visual comparison.

The broader [design notes](../docs/pathfinder.md) cover future directions.
Software channels, behaviour simulation, CAD, overlays, dimensional units,
and authoring in the viewer are outside v0.

See [editing in Zed and authoring conventions](../docs/authoring.md) for the
project tasks, current editor limitations, and explicit pin-map style.
The [module boundary interface guide](../docs/module-boundaries.md) describes
`expose(...)`, which declares where module IO is physically reached.
These declarations feed the Assembly boundary/contact view and physical harness
bundles. See the [roadmap decision inventory](../work/README.md) for unfinished work.

## Kernel v2

The evaluator, the standard library, the hardware library, the examples, the
CLI and the viewer's schematic now run on kernel v2. Its whole contract is
one page, [docs/v2/kernel.md](../docs/v2/kernel.md): three records
(instance, port, net), four invariants, and two derivations (nodes and
boundaries). Everything else is an aspect a library owns, a derivation, or a
consumer. The reasoning is in the [decision log](../docs/v2/decisions.md)
and the order of work in the [plan](../docs/v2/plan.md).

| Crate | Holds |
| --- | --- |
| `pf-ir` | the three records, the invariants, nodes, boundaries, provenance, a diff |
| `pf-assemblies` | assembly kinds and domains as typed words, the shared aspect types, derived mates |
| `pf-eval` | the Starlark evaluator, emitting those records |
| `pf-cli` | `pf build` and the reports; writes the records plus a `derived` section |
| `pf-graph`, `pf-harness` | kernel v1, kept building beside v2 until the last step of the plan deletes it |

What changed for an author:

| v1 | v2 |
| --- | --- |
| `links = [Contact("a", "b")]`, chained for more than two points | `nets = [["a", "b"]]`, one net of any number of pins |
| a cable is one component with pins `A.1`, `B.1` | a cable is a module of core components `W1/1`, each with ends `a` and `b`; one wire is one component |
| `expose(...)` says where an io is reached | nothing: the boundary is derived from the ports on the io's net |
| `mate(x, "male")` | nothing: two faces on the same nets are a pair; a type states its face in its `mating` aspect |
| `Layout(...)` in the sheet | a formboard or layout file beside the sheet, read by the layout crates when they exist |
| a pinout disagreement or a wrong gender is an evaluation error | a finding, for a check engine that is separate, optional and not built yet |
| `x10 = io("x10", Field)` | the same, or `x10 = io(Field)`: a net, interface instance, io or config takes the name of the variable it is assigned to |
| `Cabinet()`, `Net`, `require()` are builtins | they are std, and every sheet starts with them through `@pf/prelude.star` |
| `--overlay` | gone; attribute inputs with provenance arrive with their first customer |

`tests/conformance.rs` is the gate: it builds a v1 `pf` from the pinned merge
of PR #2 and checks that every example and fixture produces the same nodes
under both kernels, after a small table of port renames.

The sections below from **Physical layout and the loom** onward, and the
[module boundary guide](../docs/module-boundaries.md), still describe kernel
v1 where they mention `Layout`, `expose`, `mate`, links, overlays or the
checks built into the graph crate. They are rewritten when v1 is deleted.
The viewer's Assembly and Loom drawings are switched off until the layout
crates read their files.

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
layout. Child modules and assemblies expose IO sockets. Cables, tubes, wires,
and other components marked `edge` become labelled edges; a bundle is labelled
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

Edge-only hardware that links exactly two things folds into its connection: a
cable, tube, wire, or terminal becomes a labelled line rather than a box. Other
hardware stays a box, so a terminal strip remains a place where two named
connections meet at one potential. `Presentation(draw=)` overrides that choice, and a
drawing never folds away everything it contains, so opening a cable still shows
the cable. An io group with nothing attached is not drawn.

Clicking a line selects the connection itself and follows its potential through
every module, assembly, and component that shares it; the inspector says how
many ports across how many objects are highlighted, and Escape clears it. The
details give the carrier and its documentation, both endpoints in context, the
interface when bundled, and a row per conductor with colour, gauge, length,
kind, and its nets. Double-click a folded connection, or use its **Open
connection drawing** action, to open the carrier's own drawing.

**Connectivity**, **Assembly**, **BOM**, and **Validation** are available at every scope.
Connectivity shows logical IO and connections. Assembly shows physical access
points and harness bundles in the parent scope, or authored Loom/component
placements inside an assembly. Missing or partial layout data is explained in
the selected view. Switching views preserves physical selection and the followed
potential. Follow a pin in Connectivity, then open the harness in Assembly to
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
in Connectivity. Enabling only one domain shows its representation without the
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

A schematic says what is connected. A *layout* says where the hardware sits and
which run of harness carries what. `Layout()` declares one on the assembly it
belongs to — a component sits in a loom, it does not contain one — and
`@pf/routing.star` supplies the helpers that author it.

```python
load("@pf/routing.star", "place", "branch", "section")
Harness(name = "SPLIT-HARNESS")
Layout(
    placements = {"X1": place(at = (0, 150)), "X2": place(at = (760, 60), rotation = 180)},
    branches = {"B1": branch(at = (420, 150), label = "Breakout")},
    sections = {
        "S1": section("X1", "B1", length = mm(600), carries = ["W1", "W4"]),
        "S2": section("B1", "X2", length = mm(400), carries = ["W4"]),
    },
    source = "authored flattened layout; the sheet is not to scale")
```

Names are written the way the assembly's own sheet writes them and resolved
against it, so a layout and a schematic name one set of parts. A section ends at
placed hardware or at a branch point; the two share one namespace, and a name
that is neither is refused at the source.

**Placement coordinates are drawing coordinates.** They order the sheet, they
are not measured, and nothing reads a length back out of them. Every dimension
is the authored `length` of a section, in the layout's declared `units` — `mm`,
because a route dimension with no stated unit could not be compared with a cut
length stated in one. A section nobody measured states no length, and the checks
report that rather than completing the sum from the drawing.

A **breakout** is mechanical. The conductors leaving it are the conductors that
arrived, and none of them is joined to another; a conductor that actually
divides is a splice, which is a component with ports of its own. `carries` names
cable and wire instances, and their conductors come from those instances — a
route never invents a conductor.

Three checks join the engine described below:

| Check | What it asks |
| --- | --- |
| `route-membership` | Is this cable on a route section at all? |
| `route-continuity` | Do the sections carrying it meet, and do they reach everything it is terminated at? |
| `route-length` | Does its cut length cover the run it has to make? |

A conductor carried into three sections at one point fails `route-continuity`
with that reason: a breakout divides a bundle, not a conductor. Sections that
never meet fail as two pieces of harness. Hardware the layout does not place is
reported as insufficient rather than unreached, because nobody has said where it
is. `route-length` fails a cut shorter than its route, and where the cut is
longer it says the difference is spare material, not an allowance anybody
authored. `pf cutlist` reports the same two quantities side by side: `length` is
the cut, `route` names the sections and their total.

Both the evaluator and saved-graph validation reject a layout on something that
is not an assembly, a placement or a carried instance outside it, a section that
starts and ends at the same point, a duplicate route point, a rotation outside
0–360, an unknown unit, and a section length in a unit the layout did not
declare.

### Requirements and overlays

A requirement is a stated constraint, and it is a check, not an invariant:

```python
require("max-length", at = [W101, W102], limit = mm(5000))
require("isolated", at = [temperature.p, coil.out])
require("voltage-drop", at = W103, max_percent = 3)
```

`require(check, at, **params)` stores the constraint in the module's
`requirements` aspect; `at` takes components, modules, ports, port groups or
nets. Each build reports one finding per requirement. The engine implements
`connected` and `isolated` (ports or nets, through links) and `max-length`
(instances whose `length` attribute is in mm); any other check is reported
`insufficient` with the message that nothing implements it, so a requirement
can never read as met by default.

An overlay supplies values from outside the source, keyed by instance path
relative to the root (`""` is the root):

```json
{"source": "formboard export 2026-10-01",
 "instances": {"W-FIELD-1": {"layout": {"units": "mm", "placements": []}},
               "W-FIELD-1/W1": {"attributes": {"length": {"value": 17500, "unit": "mm"}}}}}
```

`pf build plant.star --overlay formboard.json` merges it after evaluation and
before derivation (repeat `--overlay` to apply several in order), so the
checks run on the merged values. An overlay can set attributes, replace a
module's `layout`, and set extension aspects. Each value it supplies records
`overlay` provenance with its source, which the inspector shows; values without
provenance are authored.

### Specification records and engineering checks

`@pf/specs.star` records what a manufacturer states, in the units it states it.
`MatingInterface()` goes on a connector housing's `ComponentType`, and
`ContactSpec()` describes one contact's accepted wire.

```python
MatingInterface(family = "demo-4", role = "plug", key = "A",
    cavities = ["1", "2", "3", "4"],
    mates_with = [interface_id("demo-4", "receptacle", "A")],
    correspondence = {"1": "1", "2": "2", "3": "3", "4": "4"},
    contacts = {"1": ContactSpec(role = "pin", termination = "crimp",
        accepts = [mm2(0.5), mm2(0.75)], insulation = (mm(1.3), mm(2.1)))},
    terminations = {"1": "back.1"})
```

An interface ID is `family/role/key`. Two housings mate because both records
say so and say how their cavities correspond — never because they have the
same contact count and opposite genders. A cavity is a hole in a housing and a
port is an electrical connection; `terminations` is the only record joining
them, naming the port whose wire is crimped into each cavity's contact.

`pf-graph` owns the shared records, structural validation, connectivity, and
generic connector mating/contact checks. `Design::review()` rebuilds those
generic checks with `derive_nodes`; they apply in cabinets and other assemblies
as well as harnesses.

`pf-harness` depends on `pf-graph` and adds harness route membership, continuity,
and length checks. The CLI explicitly runs `pf_harness::review()` after graph
derivation for both source evaluation and saved JSON, including watch builds and
comparison baselines. Harness processing is not a dependency of `pf-graph` or
`pf-eval`. Embedders that need harness findings call it after evaluation too.
`analyze_assembly()` reviews one harness; `analyze()` reviews all harnesses without
mutating the design. Each carrier belongs to its nearest assembly, so nested
assemblies do not produce duplicate route findings. Without a layout, each
routable carrier has an insufficient `route-membership` finding. Continuity and
length checks need authored sections. These rules apply to `Harness` assemblies;
placement-only cabinets and boards do not acquire harness checks.

Generic BOM, connection, and material-length reports remain in the CLI library;
`pf_harness::route_summary()` enriches cut-list rows with their harness routes.
Hardware identities are shared across reports and drawings. Findings retain
`at` for older consumers and add typed `subjects`, exact affected-instance
`coverage`, and `domains`. Layout references carry their assembly scope explicitly.
Coverage does not imply every descendant of a named assembly was checked.
Old graphs without this metadata remain readable; the browser resolves legacy
subjects through actual record indexes, while loading through the CLI recomputes
the findings. Findings are rebuilt, never authored. Each reports one of four outcomes:

| Outcome | Meaning |
| --- | --- |
| `pass` | The rule applied and was satisfied |
| `fail` | The rule applied and was not satisfied |
| `insufficient` | The rule could not be applied: a record is missing |
| `not-applicable` | There is nothing here for the rule to judge |

**A rule that could not be applied has not been passed.** `pf check` reports
"not validated: specifications are missing" whenever anything is insufficient,
however many checks passed, and never prints a green summary in that case.
Nothing here fails a build: an incomplete design stays explorable, and
`pf findings SOURCE` prints every finding as JSON.

`mating-interface` checks each mated face; `contact-wire` checks each cavity.
A contact judges conductor size and insulation diameter separately, because a
wire can be the right gauge and still be too thickly insulated to fit. Sizes
are compared in the unit they were supplied in: equal areas in two unit systems
are reported as insufficient evidence rather than converted, since numerical
equivalence does not prove a commercial size is approved for a contact. A
conductor's `insulation` diameter comes from `Core(colour, gauge, insulation)`
and stays absent unless a datasheet supplies it.

Every finding's `at` lists the instances, ports, and conductors it is about,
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
never propagated through a whole potential. Connectivity paints wire colours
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

The node is the whole potential: every net joined by a physical link, with
its branches. Components never implicitly join their own ports, so a closed
valve is two potentials, not one. The stand's `plant/TT-101:1` reaches
`plant/CAB-1/A_RTD:1` over 16 ports through probe cable, junction-box
terminal, harness cable, crimped lead end, harness connector, cabinet
connector, and cabinet terminal.

The viewer answers what is connected to what and what changed; it deliberately
stops there. Ordered path finding between two chosen ports, and anything else
that needs a workflow of its own, belongs in a tool built on `design.json`
rather than in this lens on it. That is what the published graph is for: nodes,
links, and ports are all there, and nothing here is privileged over what
another tool can compute from the same file.

`pf build ... --against previous.json` embeds the validated previous graph
alongside the new one. Added records are green, removed records red/dashed,
and changed records amber; the labels and record details also identify the
state. **Hide unchanged** keeps changed records and their necessary ancestor
or endpoint context. The previous values of changed records are available in
details. Removed instances and ports remain navigable, and clicking one
follows its wiring in the build that still has it — the highlight says which.
Connectivity from different snapshots is never joined. New builds must have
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

## Implemented Starlark subset

The evaluator uses [starlark-rust](https://docs.rs/starlark/0.14.2/starlark/)
with the standard dialect and these additional globals:

| Declaration | Meaning |
|---|---|
| `Net(name=None)` | Create an electrical net |
| `Line(name=None)` | Create a fluidic net |
| `Component(name, *, pins=None, pin_aliases=None, part=None, links=None, properties=None, tag=None, prefix=None, doc=None)` | Declare a leaf component and return its ports; `pin_aliases` maps source names to existing physical pins, an optional prefix is recorded in properties, and `doc` documents this component |
| `Part(**fields)` | Capture arbitrary JSON part metadata |
| `link(a, b, *, role="conductor", kind=None, **attrs)` | Declare a path between two of a component's own pins, by name; `role` is `conductor`, `screen`, or `contact` |
| `mm(value)`, `mm2(value)`, `bar(value)`, `DN(value)` | Create an immutable value with `value` and `unit` fields |
| `Module(path)(name=..., **arguments)` | Evaluate hardware under a new child instance |
| `io(name, type, *, optional=False)` | Declare a module connection and export its handle |
| `mate(component, gender, *, face="face", pinout=None)` | State that a component is one half of a mating pair: its pins named `face.*` mate with the opposite-gender half whose face sits on the same nets. Pairs are derived (`Design::mates()`), never named |
| `require(check, at, **params)` | State a constraint on this module for a check engine to verify; unimplemented checks are reported insufficient |
| `conforms(value, type)` | Whether a value is a connection of `type` (Net, Line, interface, or array), as `io()` checks its argument |
| `expose(io, *, at=None, kind=None, pins=None, name=None)` | Declare where module IO is physically reached: at ports, a port group, a component, a dict of ports, or a child module's own access |
| `config(name, type, *, default=..., allowed=...)` | Resolve and validate a module parameter |
| `interface(**fields)` | Define an interface type, with connection fields and optional metadata |
| `array(type, n)` | Define a fixed-length array of connections |
| `Board(**attrs)`, `Cabinet(**attrs)`, `Harness(**attrs)`, `Skid(**attrs)` | Declare the current module's assembly |
| `Presentation(*, kind=None, purpose=None, lens=None, draw=None, symbol=None)` | Describe how the current module is presented (its `presentation` aspect): its physical type, a short purpose, a preferred drawing lens, and whether it is drawn as a `box` or a `connection` |

`pins` accepts either a dictionary of net handles or a list of electrical pin
names. A dictionary entry with `None` also declares an unbound electrical pin.
Use `Line()` for fluidic pins. Declared unbound pins receive a fresh net when
the component is created, including pins that are never accessed; every IR
port must reference a net. Their net names derive from component and pin
names, with dots and percent signs escaped in the ID to keep it unambiguous.

```python
source = Component("X1", pins=["positive", "return"])
sink = Component("X2", pins={"1": None, "2": None})
Component(
    "W1",
    pins={"a": source.positive, "b": sink["1"]},
    links=[link("a", "b", kind="wire", gauge=mm2(0.5))],
    part=Part(kind="wire"),
)
```

`component.pin` and `component["pin"]` return the same **port**: one contact of
that component, with `.net`, `.domain`, `.name` and `.component`. A port is
accepted wherever a net is, because a connection is made at a contact, so
`pins={"a": source.positive}` connects W1's `a` to the net X1's `positive` is
on. Two ports compare equal only when they are the same contact; compare
`.net` to ask whether two contacts are connected. Indexing supports
numeric-looking or dotted pin names; unknown pins are errors. Nets cannot be
forged by passing strings. Pins sharing a dotted prefix form a group:
`connector.face` holds `face.1`, `face.2`, … keyed by what follows the dot.

A link joins two of its own component's pins, named as the component declares
them, and belongs to that component; there are no links outside a component,
and a jumper is a component too. Its `role` is what it physically is, and
every consumer branches on the role, never on `kind`:

| Role | Use for | Routed | Crimped | Coloured |
|---|---|---|---|---|
| `conductor` | wire, core, drain wire, tube, hose | yes | yes | yes |
| `screen` | braid or foil shield | yes | no | no |
| `contact` | connector contact, terminal bar, splice joint, shield bond | no | no | no |

Implicit net names compose from the declaration that created them: a module's
io `rtd` becomes `io.rtd`, an array element `io.rtd[0]`, and an interface field
`io.rtd[0].p`, giving `plant/JB-1/net:io.rtd[0].p`. Only authored text is
escaped — a dot or percent sign inside a name the author wrote becomes `%2E` or
`%25`, so `a.b:c` and `a:b.c` cannot collide — and Pathfinder's own separators
stay readable.

That escaping is identity, not language. The **ID** keeps it, which is what
makes it unique; the net's **name** reads back the way the author wrote it, so
a component called `X1.N5` is reported as `X1.N5.1` and never as `X1%2EN5.1`.
Joining is where the two dots have to be told apart, so `Net()` and `Line()`
take the parts as a list — `Net(["X1.N5", "1"])` — and escape and join them
themselves. A single string is a name the author chose and is left alone.

Quantities serialize as `{"value": 2500, "unit": "mm"}`. They support equality
and field access, without dimensional arithmetic or conversion. Part fields,
properties, and link attributes capture JSON data at declaration time,
including nested quantities. Metadata dictionary keys must be strings and
numbers must be finite. Cycles or nesting beyond 64 levels are rejected.

Functions, comprehensions, lists, dictionaries, and standard Starlark builtins
work in source files and loaded helpers. Behaviours, fittings, dimensional
units, channels, and overlays remain outside the implemented language.
Evaluation errors include their source file and span. A failed evaluation
leaves previous build artifacts intact.

`pf_eval::evaluate(path)` reads a file; `evaluate_source(filename, source)`
supports in-memory callers with dependencies resolved relative to that filename.
Both return a canonical `Design` or an `EvalError` carrying a graph `Diagnostic`.
The root instance name comes from the file stem. Source module paths in the IR
are relative to the project root, or start with `@pf/` for standard modules.

## Modules, interfaces, and assemblies

Each `Module(path)` call evaluates in a fresh Starlark environment. Values
passed as config and config defaults are copied into the new environment;
mutable lists and dictionaries are not shared between instances. Connections
keep their net/bundle IDs across those environments. The returned module
handle exposes its declared IO as `instance.x` or `instance["x"]`.

For example, `endpoint.star` can contain:

```python
n = config("n", int, default=2)
x = io("x", array(Net, n))
Component("X", pins={str(i): x[i] for i in range(n)})
Board()
```

Its parent can instantiate and connect two copies:

```python
Endpoint = Module("endpoint.star")
a = Endpoint(name="A", n=2)
Endpoint(name="B", n=2, x=a.x)
Skid()
```

An omitted IO gets fresh owner-local nets, including omitted optional IO.
Required IO may be wired after instantiation: after the complete graph is
built, each leaf net of omitted required IO must share a node with a port
outside its declaring module. Otherwise evaluation reports dangling required
IO at the declaration. Supplied IO is checked against its declared type at
the module call. Unknown argument names and duplicate declarations are errors.
`name` is reserved for the instance name.

`io` and `config` must appear as direct top-level assignments. Declaring them
inside functions, loops, or comprehensions is not supported. Config accepts
`str`, `int`, `float`, `bool`, `list`, `dict`, the quantity helper types (including `awg`),
`Part`, and `Interface` for a generic interface parameter. `allowed` is an
optional list; `None` is accepted when the default or allowed list permits it.

`load()` imports functions, types, and values. Loaded files may define a
`Module(...)` factory, but cannot instantiate hardware at load time. Helpers
called from hardware files record their components under the calling instance.
Relative `Module(...)` paths resolve at the factory's source location.

Paths resolve as follows:

| Syntax | Base directory |
|---|---|
| `parts/Probe.star` | Directory of the file declaring the load or factory |
| `//lib/interfaces.star` | Root input file's directory |
| `@pf/generics.star` | This checkout's `std/` directory |
| `@hardware/electrical.star` | Named library in the nearest `pathfinder.json` |

Dependency cycles and paths escaping the project/standard roots are rejected.
There is no module evaluation cache. Embedders can override both roots using
`evaluate_with_options(path, &EvaluateOptions { ... })`.

An interface is a nominal type: two separate definitions with the same fields
are distinct types. A shared type should live in a loaded library:

```python
Rtd2Wire = interface(p=Net, n=Net)
Mixed = interface(rtd=Rtd2Wire, channels=array(Net, 2), process=Line)
```

`Rtd2Wire("RTD")` creates a named bundle of fresh nets.
`Rtd2Wire(p=some_net, n=other_net)` creates a view over existing nets.
Omitted fields receive fresh nets. Field access works as `bundle.p` or
`bundle["p"]`; array values use normal list indexing and slicing. `ITF.fields`
preserves field declaration order. Non-type fields are interface metadata,
available through attributes such as `ITF.cable.gauge`.

A module's leading string literal is its documentation, exactly as in Starlark
and Python, and every instance of that module carries it. Components are
documented where they are declared, with `doc=`:

```python
"""Connectorized field harness between the tank skid and the junction box.

Both ends are male connectors on a single cable, so the harness can be
unplugged without disturbing the cabinet wiring.
"""
Component("FV-201", pins = {"a": Line("fill_a"), "A1": fill.out},
    doc = """Normally closed fill valve, energize to open.

    The coil is not part of the process path.
    """)
```

Nothing else becomes documentation: not comments, not a string further down
the file, and not a loaded library's own docstring. Continuation lines lose
their common indentation, so an indented triple-quoted string reads as
written; blank lines separate paragraphs and other line breaks are preserved.
An empty `doc=` is an error. Documentation describes the definition, so
repeated instances share it; per-instance wording belongs in `Presentation(purpose=)`,
which can be computed from config. Instance documentation is saved as the
optional `doc` field, and graphs written before it existed still load.

`Presentation` records how a module is presented, not what it is made of. It
creates no ports, links, or parts, and stores its fields as the instance's
`presentation` aspect. A component type's `purpose=` sets the same aspect on
each of its instances:

```python
Presentation(kind = "terminal strip", purpose = "field landing", lens = "electrical")
```

Each field is optional, but a call needs at least one. Blank values, an
unknown lens or draw mode, a second `View` on the same instance, and use during
`load()` are errors. `lens` accepts `overview`, `electrical`, or `fluidic`.
`draw` accepts `box` or `connection` and
overrides the folding rule below, which is how a set of crimped lead ends stays
a place while a cable becomes a line. Because it runs during instance evaluation, `purpose`
can be derived from config, giving each instance its own wording.

The standard directory includes quantity and assembly exports, a deterministic
colour palette, and generic `Cable.star` and `Connector.star` modules. Both
declare their own `View` identity, so a wrapper reads as a cable or a connector
rather than as a module. The cable
declares cores and an optional shield using ordinary configuration defaults;
`CableSpec`, geometry, and segregation rules are outside v0.
The connector records one contact link per contact and registers its face. Each
face bundle must be used by exactly one male and one female connector.
Registered connectors remain boxes in the graph's rendering hints even though
their contacts declare continuity.

## Shared component definitions

The low-level `Component` primitive is still available, but project assemblies
should import reusable definitions from a library. A nearby `pathfinder.json`
can map shared names to local directories, relative to the manifest:

```json
{"libraries": {"hardware": "libraries/hardware"}}
```

The evaluator searches ancestors of the root source for the nearest manifest.
`load("@hardware/electrical.star", "SpringTerminal")` then works from sibling
projects. Relative imports within a library resolve there; `//` still means the
root input project's directory. No remote fetching occurs. Embedders can set
`EvaluateOptions.libraries` to supply or override named roots. `pf` is reserved.
Watch includes the manifest and configured libraries; edits rebuild dependents.

```python
# In the shared library, declare the type once.
load("@pf/components.star", "ComponentType", "Attribute", "Pin")
Terminal = ComponentType("company.Terminal", pins = {
    "a": Pin("1", Net),
    "b": Pin("2", Net),
},
    attributes = {"rating": Attribute(int, required = True),
                  "finish": Attribute(str, default = "tin", allowed = ["tin", "silver"])},
    part = Part(kind = "terminal"),
    datasheet = "https://example.com/terminal.pdf",
    continuity = [("1", "2", "terminal")], doc = "A two-entry through-terminal.")
# In an assembly, import Terminal and instantiate it.
x = Terminal("X1", a = supply, b = load_net, rating = 24)
```

`Pin(physical, domain, required = False, doc = "")` binds a named parameter to
a physical marking. Here `a=` and `x.a` refer to contact `1`; `x["1"]` still
accesses the same net. A declaration such as `"well": Line` is shorthand when
the parameter and physical marking are identical. Parameters must be valid
identifiers and cannot collide with attributes or constructor metadata.
Continuity, symbols, mating definitions, and exported graphs keep the physical
markings; aliases do not create extra ports or change their identities.

The physical form `pins = {"1": supply, "2": load_net}` remains supported.
Supplying the same contact through both forms is an error, even if the nets
match. Omitted optional pins receive fresh nets that can be connected through
the returned handles. `required = True` requires a connection at construction,
through either form. Explicit `None` is rejected for named pin parameters;
the physical map retains its existing `None` behavior for optional pins.

The constructor rejects unknown parameters, wrong types, missing required
values, disallowed values, unknown pins, and pin-domain mismatches. Omitted pins
receive fresh nets in their declared domains. `Attribute` supports scalar and
quantity types, plus lists/dictionaries; nested container contents are not
schema-checked. Optional fields can be omitted, but explicitly passing `None`
is rejected. Type definitions copy their schema and defaults.

Common `datasheet`, part data, documentation, symbols, and continuity belong to
the definition. `name`, `pins`, `tag`, and `purpose` are common instance inputs.
A safe HTTP(S) datasheet link and declared attributes appear in the inspector.
Type identity, attribute values, and the declared schema are retained in JSON
properties. Saved JSON metadata is not revalidated against type definitions.

`ComponentType` is implemented as a reusable callable Starlark factory, not a
Python inheritance system. Library functions can define parameterized variants;
`Module` remains the mechanism for assemblies with typed config and IO.
`part_attributes` maps declared attributes into a part dictionary for correct
BOM grouping. A type's `links` are `Conductor(a, b)`, `Screen(a, b)` and
`Contact(a, b)` declarations over its own physical pins; each may map declared
attributes to link attributes and supply fixed construction data, as
`std/harness.star` does for cable cores.

`CableType` and `Core` in `@pf/harness.star` define a cable's actual numbered
conductors, colours, gauges, twist groups, shield groups, and drains. A definition
can expose named ends with `pin_names = {"a": "A.1", "b": "B.1"}`; its instances
then accept `Wire("W1", a = source, b = sink, length = mm(250))`, and `wire.a`
accesses the original `A.1` port. The physical `pins` map and `tag` remain
available. `awg(0..40)` records AWG directly; no
AWG/mm² conversion is performed. `mm2()` remains supported. Pair membership
creates no continuity; screens and drains have physical pins and links.
See the [harness showcase](../examples/harnessing/README.md) and the
[WireViz comparison](../work/wireviz-coverage.md) for examples and limitations.

## Physical allocations

`Component(pins={"A1": signal})` separates a physical pin designation from its
connected net. Module IO continues to describe logical interfaces. The viewer
resolves a module contact to descendant ports on the same direct net and shows
the physical pin designation when that endpoint is unique. Net names appear
on wires. The detail view provides a linked Pin / Net table grouped by component,
including descendant pins for modules and all direct endpoints for connections.
It retains logical socket names internally for symbols and grouping; drawing
anchor numbers never allocate hardware pins. Ambiguous contacts retain their
logical label and expose all physical endpoints in connection details.

The generic connector and cable are component types, loaded with
`load("@pf/generics.star", "Connector", "Cable")`; each call is one component
whose pins are grouped by side (`face.*`, `back.*`) or end (`A.*`, `B.*`). The
generic connector accepts `pinout`, a dictionary from every interface field
to its physical contact designation:

```python
Connector(name = "J1", ITF = Signals, face = mating, back = internal,
    gender = "female", pinout = {"enable": "7", "return_": "2"})
```

Its component pins become `face.7`, `back.7`, `face.2`, and `back.2`. Both mating
halves must declare the same assignment. Missing fields, duplicate designations,
and disagreement between mating pinouts fail validation. Saved graphs also
validate that each allocated face contact actually carries the declared field.
Older graphs and connector calls without `pinout` keep logical contact names;
a pair with only one allocated half fails rather than assuming a mapping.

Cables accept `core_map` with the same field-to-designation shape and require
`core_colours` keyed by physical core ID when allocated:

```python
Cable(name = "W1", ITF = Signals, A = source, B = destination,
    core_map = {"enable": "7", "return_": "2"},
    core_colours = {"7": "GN", "2": "BN"})
```

Allocated core links record `core` and `circuit` alongside colour, gauge,
and length. Without allocation, a `colours` list is taken in interface field
order; with neither, the generic cable takes its core order from DIN 47100 and
records `colour_scheme` in its part spec, so the inspector can say where the
colours came from. A stated construction credits no scheme. Assignments are explicit design data, not manufacturer validation.
The stand example's numbered terminal strips accept `positions` and reject
positions outside their configured capacity. Unused positions contain spare
through-terminals with the same continuity as allocated ones.

`pf connections SOURCE` emits JSON with `connections` (direct electrical nets,
circuit names, component-pin endpoints, and a status) and `conductors` (every
routed link: its component, role, kind, the exact port at each end, and its
attributes). Status is
`point_to_point`, `unconnected`, or `junction_requires_routing`. It never expands
a transitive potential into invented wire runs or chooses an order for branches.
Connector mating is included among the connection requirements. The report is
not a cut list or a certification that every component has been physically
allocated; legacy logical pins remain visible as authored.

## Graph API

```rust
use pf_graph::{Attributes, Builder, Domain, InstanceKind, LinkRole};

let mut b = Builder::new("plant", "plant.star")?;
let a = b.net(Domain::Electrical, Some("supply"))?;
let z = b.net(Domain::Electrical, Some("load"))?;
b.begin_instance("W1", "Wire.star", InstanceKind::Component)?;
b.port("a", &a)?;
b.port("b", &z)?;
b.link("a", "b", LinkRole::Conductor, Some("wire"), Attributes::new())?;
b.end_instance()?;
let graph = b.finish()?;
# Ok::<(), pf_graph::GraphError>(())
```

`current_instance_mut()` exposes metadata for assembly, io, config, part, tag,
properties, and future declarations. `bundle()` creates interface views over
net/bundle references, including arrays and nested fields. `finish()` checks
references and domains, derives nodes using union-find, rebuilds net port
lists and edge markers, and orders records deterministically. It rejects open
child scopes. The root stays open until `finish()`.

`Design::validate()` checks authored records; it does not trust or check cached
derived records. After reading external JSON, call `Design::derive_nodes()` to
validate and reconstruct those records. `diff(&before, &after)` compares two
canonical designs, producing added, removed, and changed IDs separately for
instances, ports, nets, bundles, links, and nodes. Diagnostics are
not graph objects and do not participate in this diff.

IDs are opaque to consumers:

| Record | ID rule |
|---|---|
| Instance | `parent/local-name` |
| Port | `instance:pin-name` |
| Named net | `owner/net:name` |
| Anonymous net | `owner/net#ordinal` |
| Bundle | `bundle:instance:name` |
| Link | `component/link#ordinal` |
| Node | `node:` followed by the lexicographically smallest member net ID |

Net owners are always modules, even when created inside a component. Anonymous
net counters are local to each owner module; link counters are local to
each component. Named nets do not consume anonymous ordinals. Local names
cannot contain `/`, `:`, `#`, or control characters. Bundle separators use `:`
so dots in instance or interface-field names cannot cause ID collisions.

Adding an unrelated node does not renumber existing nodes. Merging or splitting
a node can change its representative ID, and inserting an anonymous net or
link before existing anonymous records shifts their later ordinals. Prefer
named nets and named child instances where variable-driven additions need
stable identity. Nodes include isolated nets, and continuity never follows
from a component's mere possession of multiple ports.

The evaluator checks connector gender pairing, omitted required IO, and
interface typing. The graph crate independently checks record references,
ownership, and domains.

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

The graph integration tests build a cable between two connectors, assert the
full node membership, round-trip JSON, add a core, check domain failures and
cross-assembly continuity, and verify deterministic reconstruction. CLI tests
exercise generated artifacts, HTML escaping, argument parsing, source errors,
and preservation of previous output after evaluation fails. Evaluator tests
cover the valve and cable fixtures, quantities, metadata, port handles,
stable implicit net IDs, and invalid declarations with source locations.
Module tests cover fresh instance/config state, load resolution, shared types,
arrays, assemblies, connector pairing, and the fourteen-port acceptance fixture.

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
Connectivity, Assembly, BOM and Validation at every module scope in light and
dark themes. Empty/unavailable views remain in the gallery. The capture script
requires the same Playwright/Chromium setup as the browser tests and accepts
`PF_BROWSER` for the Chromium executable. Its inventory records each view,
scope, theme and provider; rendering errors produce a failing exit status. See the
[archived component review](../work/archive/viewer-component-review.md) for the
2026-09-07 findings and corrections.

The canonical default graph is checked against `tests/fixtures/stand-1.json`.
If an intentional graph change breaks the golden test, build to a temporary
output, review the graph delta, and then replace the golden JSON explicitly.
CI never regenerates it. Rejection fixtures under `tests/fixtures/reject/`
cover incompatible interfaces, unresolved conductors, cross-domain links,
connector gender/interface failures, unknown arguments, missing config,
representation bindings, and a layout on something that is not an assembly;
the other evaluator tests cover the remaining v0 declaration and resolver
errors. Software/channel, current/gauge, fluid pressure/medium, and device
address rules from the design notes remain outside this implementation.

See [third-party notices](viewer/THIRD_PARTY.md) for the pinned layout library,
source archive, checksum, and license. Browser test dependencies are locked
and are not runtime or build dependencies of the generated viewer.
