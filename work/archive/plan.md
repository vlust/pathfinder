# Pathfinder v0: completed plan

Archived 2026-09-14: completed v0 history, with no remaining v0 implementation.
Examples, counts and future exclusions below describe the earlier milestone.
Use the [implementation reference](../../pathfinder/README.md) for current behavior
and the [decision inventory](../README.md) for remaining proposals.

This records the completed v0 scope and implementation milestones. Paths
and commands below are relative to the repository root. Use the
[implementation reference](../../pathfinder/README.md) for current development
commands and the supported language.

Goal, in one sentence: **a system defined in `.star` files evaluates to a
JSON graph, and a static HTML page lets you browse that graph by assembly,
follow a node across boundaries, and see what changed when a variable
changed.** Nothing else. Software integration, simulation, CAD, autolayout
and the telemetry mapping are later phases and are listed at the end only so
the v0 design does not block them.

The demo this is built for: open `plant.star`, change `n_probes = 1` to
`n_probes = 2`, run `pf build`, reload the page, and the second probe, its
cable, its terminals and its card channel appear, highlighted as new.

## Implementation status

Phases 0–6 are implemented in `pathfinder/`. The evaluator builds the v0
subset into a canonical JSON graph; the CLI supports build, check, netlist,
BOM, watch, scoped config overrides, and comparison against a previous graph.
The self-contained viewer includes an instance tree, record details, ELK
assembly layout, collapsed module IO, labelled cable/tube edges, node badges,
physical tracing, search, and added/removed/changed records with a changes-only
filter. Removed hardware remains inspectable and traceable in its own snapshot.

`examples/stand-1/plant.star` builds the reduced P&ID, cabinet, harness,
junction box, and four field cables. The default is 60 instances, 172 ports,
96 nets, 70 segments, and 26 nodes. `--config n_probes=2` produces 68 instances,
210 ports, 117 nets, 86 segments, and 31 nodes, preserving the original probe's
connectivity. Its RTD trace includes 18 ports and 8 segments, including the
added cabinet and junction-box terminals. The earlier phase-3 fixture still
checks the fourteen-port, six-segment connection without those terminals.

CI runs Rust checks, the reviewed `stand-1` golden graph, v0 rejection
fixtures, JavaScript graph tests, and Chromium acceptance tests covering file
previews, navigation, tracing, diff, and live HTTP refresh. See the
[implementation reference](../../pathfinder/README.md) for runnable commands,
the implemented language subset, and remaining v1 exclusions.

Phase 3 semantic clarification: omitted required IO creates fresh nets so
the parent can connect an exported handle after instantiation. Its dangling
check runs after the full graph is built, on every leaf net of that IO.
Supplied IO types and unknown io/config argument names are checked during
instantiation. `load()` libraries provide definitions and values; hardware
is instantiated through `Module(...)`, in a fresh environment each time.

Review clarifications applied before phase 1:

- Node IDs use `node:<smallest member net ID>`, replacing global `N#ordinal`
  numbering so unrelated additions do not renumber existing nodes.
- Named nets use `owner/net:name`. Anonymous net and segment ordinals remain
  owner-local and can shift on insertion; stable variable-driven expansions
  should use named nets and child instances.
- Bundle IDs use `bundle:instance:name` to avoid ambiguity with dots in names.
- Reserved instance `declarations` and derived `edge` fields are present from
  the first IR version. Nested interface bindings can hold references,
  arrays, and field maps.
- The phase 2 valve fixture must not unconditionally join its fluid ports:
  the design models a normally closed valve. Any reduced continuity demo
  must use a physical wire or tube, or explicitly be a different component.

The illustrative JSON below remains a design sketch; the implemented ID
rules are documented in the README. The demo script uses the current example.

## 1. Scope

### In

| area | v0 has | v0 does not have |
|---|---|---|
| language | `load`, `Module(path)`, `io`, `config`, `Net`, `Line`, `interface`, `array`, `Component`, `Part`, `segment`, port handles, `tag`, `Board`/`Cabinet`/`Harness`/`Skid`, `Connector` faces with gender check | `device`/`channel`/`Signal`, `behaviours`, `geometry(...)`, overlays (`Design`/`amend`/`add`), units with dimensions, `check()` beyond the built-in rules |
| domains | electrical and fluidic, as a property of the net type | software, mechanical |
| checks | interface mismatch at a call site, net crossing domains, one male + one female per face, unknown io/config name, dangling required io | fluidic PN/DN agreement (cheap, stretch), library rules |
| IR | one JSON file: instance tree, ports, nets, bundles, segments, derived nodes, assemblies, diagnostics | any second format |
| viewer | static HTML, one file, JSON inlined; assembly box view with automatic layout; click into; instance and net detail; node highlight across assemblies; trace between two ports; search; diff against a previous build | editing, layout persistence, CAD views, hand-placed symbols |
| CLI | `pf build`, `pf check`, `pf netlist`, `pf bom`, `pf watch` | package registry, `@pf` as a real dependency (it is a directory) |
| example | `examples/stand-1/`, the runnable GN2 stand, kept green in CI | speculative examples using unimplemented language features |

### Out, explicitly

- Channels, devices, signals, telemetry mapping, firmware HAL. The graph
  model leaves room (instances can carry arbitrary declarations), nothing
  more.
- Units. A quantity is a number plus a unit string, `mm(2500)` evaluates to
  `{value: 2500, unit: "mm"}`, compared only for equality. Dimensional
  analysis comes with the fluidic checks.
- Overlays. The IR is designed so an overlay is a transform on it later, but
  v0 does not implement `Design`/`amend`.
- Any attempt at Zener compatibility beyond borrowing the surface syntax.

## 2. Decisions

These are made, not open. Push back on any of them before phase 1 starts,
because each one is expensive to change afterwards.

1. **Rust + starlark-rust.** pathfinder.md already chose this and the reasons
   still hold: the same evaluator has to run under an edge controller and
   behind a web UI later, and starlark-rust is the implementation Buck2 and
   Zener run on. Stable Rust is the development toolchain.
2. **The IR is a graph, not a netlist.** Ports, nets, segments as first-class
   records; nodes derived and stored alongside so the viewer does not
   recompute them. This is pathfinder.md §3 taken literally and it is the
   thing a netlist-first prototype would have to be rewritten for.
3. **Modules are re-evaluated per instantiation.** `Module("x.star")` returns
   a callable; calling it evaluates the file in a fresh environment with the
   arguments bound to its `io`/`config` declarations and a builder recording
   everything the file creates into the current instance. Same model as
   Zener, no module cache in v0.
4. **One static HTML file, no build step for the viewer.** Plain JS, ELK
   (`elkjs`) vendored for layered layout, JSON inlined by the CLI. The file
   opens from disk and can be mailed. A framework is not needed for a tree,
   a canvas and a detail pane; if it becomes needed, the JSON contract does
   not change.
5. **Diff is in scope for v0.** It is the demo. It is also cheap: stable ids
   (instance path + port name, net path + ordinal) plus a set difference in
   the viewer.
6. **`@pf` is a directory** (`std/`) resolved by the CLI, containing the
   reusable cable and connector modules. No registry, no versions.

## 3. The IR

`design.json`, produced by `pf build`. Every id is a path so that two builds
of the same design produce the same ids for unchanged things.

```jsonc
{
  "version": 0,
  "root": "plant",
  "instances": [
    { "path": "plant/CAB-1", "parent": "plant", "module": "cabinet/CAB-1.star",
      "kind": "module",                    // module | component
      "assembly": { "kind": "Cabinet", "attrs": { "enclosure": "…" } },   // absent on sheets
      "io": { "mains": "bundle:plant/MAINS", "x10": "bundle:plant/CAB-1.x10" },
      "config": { },
      "tag": null, "part": null, "properties": { } }
  ],
  "ports":    [ { "id": "plant/CAB-1/K1:A1", "instance": "plant/CAB-1/K1", "name": "A1",
                  "domain": "electrical", "net": "plant/CAB-1/net#12" } ],
  "nets":     [ { "id": "plant/CAB-1/net#12", "owner": "plant/CAB-1", "domain": "electrical",
                  "name": null, "ports": [ "…" ] } ],
  "bundles":  [ { "id": "bundle:plant/CAB-1.x10", "interface": "Han12",
                  "fields": { "c1": "plant/net#40", "c2": "…" } } ],
  "segments": [ { "id": "plant/W-FIELD-1/W1/seg#0", "owner": "plant/W-FIELD-1/W1",
                  "a": "plant/W-FIELD-1/net#3", "b": "plant/W-FIELD-1/net#9",
                  "kind": "core", "attrs": { "gauge": {"value": 0.5, "unit": "mm2"}, "colour": "WH" } } ],
  "nodes":    [ { "id": "N#17", "domain": "electrical", "nets": [ "…" ], "ports": [ "…" ] } ],
  "faces":    [ { "bundle": "bundle:plant/CAB-1.x10",
                  "connectors": [ { "instance": "plant/CAB-1/X10", "gender": "female" },
                                  { "instance": "plant/W-FIELD-1/X1", "gender": "male" } ] } ],
  "diagnostics": [ { "level": "error", "at": "plant.star:65", "message": "…" } ]
}
```

Rules the IR encodes and the viewer relies on:

- A **component** instance has ports; a **module** instance has io. Both are
  in `instances` so the tree is one list.
- A port references exactly one net. A net lives in one domain and one owner
  module. Nets are joined only by segments; nodes are the transitive closure.
- A bundle is a named view over nets (an interface value). It is what an io
  edge in the viewer draws as one line.
- A component whose only declarations are segments, and whose ports are all
  on segment ends, is marked `"edge": true` by the builder. The viewer draws
  it as an edge. Cable, Tube, Wire fall out of this without a flag in the
  language.

## 4. Repository layout

```
pathfinder/
  Cargo.toml                 workspace
  crates/pf-graph/           graph model, ids, node derivation, IR serde, diff (pure, no Starlark)
  crates/pf-eval/            starlark-rust globals, module loader, builder, checks
  crates/pf-cli/             pf build | check | netlist | bom | watch
  std/                       the @pf directory: generics/Cable.star, Connector.star, Terminals.star, …
  viewer/                    index.html, app.js, elk.bundled.js; pf-cli inlines these
  tests/                     .star fixtures with expected design.json
examples/stand-1/            the v0 example, evaluates, checked in CI
```

## 5. Phases

These phases were completed in order. The day estimates record the original
planning assumptions. Early scaffolding was subsequently replaced by the
runnable stand and its golden graph; the small evaluator fixtures remain
regression tests.

### Phase 0: scaffold (1 day)

- `rustup`, cargo workspace, three crates, `cargo test` green on nothing.
- `pf build --help`.
- `viewer/index.html` that loads a hand-written `design.json` and prints
  the instance count. Proves the inline-JSON path.

### Phase 1: graph crate (2 days)

- Types for instance, port, net, bundle, segment, assembly, diagnostic.
- Builder API: `begin_instance`, `net`, `port`, `segment`, `end_instance`.
- Node derivation by union-find over segments. Domain check: a segment
  joining nets of two domains is an error.
- Serde to the IR. `diff(a, b)` producing added/removed/changed ids.
- Tests: a hand-built cable between two connectors yields the expected
  nodes; the diff of that graph with one extra core lists one segment.

Done when: a Rust test builds the graph of a cable between connectors and round-trips it through JSON unchanged.

### Phase 2: evaluator, leaves (3 days)

- starlark-rust with a `Net()`, `Line()`, `Component(name, pins, part,
  segments, properties, tag)`, `Part(...)`, `segment(a, b, **attrs)`,
  quantity helpers (`mm`, `mm2`, `bar`, `DN`).
- A single file evaluates to an IR with one instance level.
- Port handles: `Component(...)` returns a value; `inst.pin` yields the net
  at that pin, creating it if the pin was not given one.

Done when: `parts/SolenoidValve.star`, reduced to its ports and a segment,
builds and the viewer shows one box with four ports in two colours.

### Phase 3: evaluator, modules (4 days)

- `load()` for functions and values. `Module(path)` returning a callable.
- `io(name, type, optional=False)` and `config(name, type, default=…)`
  resolved against call arguments; unknown argument and missing required io
  are diagnostics with file:line.
- `interface(**fields)` values, `array(T, n)`, indexing `bundle[f]`,
  `bundle.f`, keyword construction `Rtd2Wire(p=…, n=…)`, slicing lists of
  nets.
- Instance tree with paths; nets owned by the module that created them;
  a fresh net for every io not supplied.
- `Board`, `Cabinet`, `Harness`, `Skid` as declarations on the current
  instance.
- `Connector(ITF, face, gender, back)` in `std/`, and the face check: for
  every bundle passed as `face`, exactly one male and one female.

Done when: the generic `std/generics/Cable.star` evaluates, and a plant file with a
cabinet, a harness, a junction box and one probe produces one electrical
node from probe pin to card terminal through fourteen ports.

### Phase 4: example and CLI (2 days)

- `examples/stand-1/`: a P&ID, cabinet, harness, JB, four
  field cables, no `device()`, no control module, no overlays. One `config`
  at the top, `n_probes`, that adds a probe, a cable, terminals and a
  channel when incremented. This is the demo variable.
- `pf build <root> -o out/` writes `design.json` and `index.html`.
- `pf check` prints diagnostics and exits non-zero on errors.
- `pf netlist --domain electrical` (flat, per node) and `pf bom` (per
  assembly, from `Part`). Both are ten-line walks over the IR and make the
  "look, it is one graph" point cheaply.
- `pf watch` rebuilds on change. The viewer polls `design.json` when served
  and does nothing when opened from disk.

Done when: `pf build examples/stand-1/plant.star` is a CI step.

### Phase 5: viewer (5 days)

In order of demo value.

1. **Tree and detail.** Left pane: instance tree, assemblies bold, sheets
   plain. Right pane: the selected instance's io, config, ports, part, tag,
   and for a net its ports and node.
2. **Assembly view.** Centre: the children of the selected module as boxes,
   ports on box edges, ELK layered layout. Child assemblies collapsed to
   their io. Edge-components (cables, tubes) drawn as edges labelled with
   their name. Bundles drawn as one thick edge with the interface name. Nets
   drawn as thin edges. Double-click enters a child; breadcrumb goes up.
   Fluidic edges in a second colour.
3. **Node highlight.** Click a port or net: every port on its node lights up,
   including inside collapsed children (badge with a count on the box).
4. **Trace.** Select two ports, get the ordered path of ports, nets and
   segments between them, listed in the detail pane and highlighted on the
   canvas across assembly boundaries. This is the §3 argument on screen.
5. **Search.** By instance name, tag, part number, net name.
6. **Diff.** `pf build --against out/previous.json` inlines both; the viewer
   colours added and removed instances, ports, segments and nodes. A toggle
   hides unchanged. This is the `n_probes` demo.

Done when: the demo script in §6 runs end to end without touching the
code.

### Phase 6: hardening (2 days)

- Fixture tests for every diagnostic in "what evaluation rejects" that v0
  covers.
- Golden `design.json` for `stand-1` in the repo; CI fails on unintended
  change.
- README for `pathfinder/` with the language subset actually implemented,
  so design proposals and implemented capabilities are not confused.

## 6. Demo script

Install the local CLI with `cargo install --path pathfinder/crates/pf-cli --locked`,
or replace `pf` below with `cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli --`.
Run from the repository root:

```sh
pf build examples/stand-1/plant.star -o out/
# 60 instances, 172 ports, 96 nets, 70 segments, 26 nodes, 0 errors
# Open out/index.html. Enter CAB-1 and click A_RTD:ch1.p.
# Return to plant: TT-101 and the collapsed assemblies show highlighted ports.
# Trace plant/TT-101/TT:1 -> plant/CAB-1/A_RTD:ch1.p: 18 ports, 8 segments.

pf build examples/stand-1/plant.star --config n_probes=2 -o out/ --against out/design.json
# 68 instances, 210 ports, 117 nets, 86 segments, 31 nodes, 0 errors
# Reload: TT-102, W105, their terminals and ch2 ports are new. Toggle Hide unchanged.

pf check examples/stand-1/plant.star --config n_probes=2 --config CAB-1.n_terminals=8
# Source error in cabinet.star: X1 has 8 terminals, allocation needs 10 (n_probes = 2)
```

Instead of an override, edit the `n_probes` config default from 1 to 2 for the
same result. `--against` reads the previous graph before publishing either
artifact, so using the output JSON itself as the baseline is supported.
Root-relative nested overrides use `INSTANCE/PATH.config`; only declared
config keys can be overridden. `watch --against` freezes its baseline at startup.

## 7. Risks

- **Starlark semantics of `io` inside comprehensions.** v0 requires direct
  top-level declarations. Whether to support dynamic IO declarations later
  remains open.
- **Layout quality.** ELK layered on a cabinet with forty terminals will be
  ugly at first. Acceptable for v0; the fix is per-assembly-kind layout
  hints (terminal strips as one node with ordered ports), not a different
  engine. Do not spend viewer time on this before phase 5.4 works.
- **Re-evaluation cost.** No module cache means a plant with hundreds of
  cables re-evaluates `Cable.star` hundreds of times. starlark-rust
  evaluates a twenty-line file in well under a millisecond; not a v0
  problem.
- **Scope creep into channels.** The moment the graph exists it will be
  tempting to add `device()`. The IR reserves a `declarations` map on
  instances for exactly that, and v0 does not read it.

## 8. What v0 leaves ready for v1

- `declarations` on instances: `device()`, `behaviours`, `geometry`
  markers land here without changing the graph shape.
- Overlays: an overlay is `IR -> IR` by instance path; the diff machinery
  from 5.6 is what shows an overlay's effect.
- Per-assembly layout files: the viewer's assembly view is the place a
  cabinet autolayouter's output is drawn; its input is the assembly's
  subgraph, already a JSON slice.
- The `edge` marker on segment-only components is what the harness view
  and a formboard renderer will key on.
