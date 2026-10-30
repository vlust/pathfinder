# Kernel v1 review

> Archived with kernel v1. The contract it refers to, `docs/kernel.md`, is
> deleted; the kernel as built is [docs/v2/kernel.md](../../docs/v2/kernel.md).

Every change request in PR #2, one section each: the problem it fixes, the code
before and after, what the graph stores, and what it means for authors. CR8,
CR9 and CR10 have step-by-step walkthroughs. Base `3da3301`, head `53920ff`.
The contract these changes implement is [kernel.md](kernel.md).

## Overview

The Rust kernel knows a small, fixed set of primitives; everything else is
library code or derivation on top of them. Lower layers never know about higher
ones.

| Layer | Contents |
|---|---|
| L0 kernel (Rust) | Instance, Port, Net, Link, Interface, Node, Aspect, Overlay. Evaluation, validation, overlay merge, diff |
| L1 std (Starlark) | ComponentType, Cable, Connector, terminal strips, aspect schemas, checks |
| L2 derivation | Pinouts, gauges, cable formation. Starlark functions first, Rust solvers later |
| L3 external solvers | Cabinet autolayout, formboard, KiCad. Results come back as **overlays** (CR8) |
| L4 consumers | Viewer, BOM, cut list, exports. They read records plus the **read model** (CR10) |

A conductor is not a kind of net. A net and a link are opposites:

| | Net | Link |
|---|---|---|
| Ends | any number of ports | exactly two ports of one component |
| Length | none, an ideal junction | real |
| Attributes | a name | gauge, colour, length, material |
| Lives | between components | inside a component |
| Example | `back.fill_out` | core 3 of cable W1, a terminal's clamp-to-clamp bar |

A wire is a component with two ports and one link. A terminal is a component
with two ports and a `contact` link. Two mated connectors are two components
whose face ports share nets.

## Review checklist

- [ ] CR1 Kernel spec
- [ ] CR2 + CR3 Ports and links
- [ ] CR4 Module access
- [ ] CR5 Generics as component types
- [ ] CR6 Attributes and aspects
- [ ] CR7 One mating model
- [ ] CR8 Overlays and provenance
- [ ] CR9 Requirements
- [ ] CR10 Read model

---

## CR1 · The kernel is written down

Commit `7b0927c`, `docs/kernel.md`.

**Problem.** Features were being added without a written definition of what is
core, so it was hard to tell when the kernel was growing.

What the page fixes in place:

- **8 primitives**, each with its identity format (`instance:pin`,
  `component/link#n`, …).
- **The layer rule**, plus: *a new IR record type needs a written reason it
  cannot be an aspect.*
- **8 invariants** the graph checks on every evaluated or saved design.
- **Checks are not invariants.** Engineering questions produce findings with
  four outcomes and never stop a build.
- A glossary (net vs ECAD "net", which Pathfinder calls a node).

| Gain | Cost |
|---|---|
| A yardstick for every future feature: primitive, aspect, library function, or solver? | Only helps if new work is checked against it |

---

## CR2 + CR3 · Ports are values, links join ports

Commit `ff0b109`, IR version 1.

**Problem.** A segment joined two *nets*. If two contacts sat on the same net,
the graph could not say which contact a wire ended on. Four different lists in
the code decided which segment kinds counted as a conductor.

Before (generic Cable, library parts):

```python
cores = [
    segment(A[f], B[f], kind = "core",   # nets
        gauge = gauge, length = length, …)
    for i, f in enumerate(ITF.fields)
]
Component(name = "W", …, segments = cores)

continuity = [("a", "b", "terminal")]
```

After:

```python
cores = [
    Conductor("A." + pin, "B." + pin,    # pins
        kind = "core",
        attributes = {"gauge": "gauge", "length": "length"}, …)
    for f in ITF.fields
]

links = [Contact("a", "b", kind = "terminal")]
```

What the graph stores for one core:

```json
{"id": "plant/W-FIELD-1/W1/link#0", "component": "plant/W-FIELD-1/W1",
 "a": "plant/W-FIELD-1/W1:A.1", "b": "plant/W-FIELD-1/W1:B.1",
 "role": "conductor", "kind": "core",
 "attrs": {"circuit": "loop_p", "colour": "WH", "core": "1", "gauge": …, "length": …}}
```

| Role | Meaning | Routed in a harness | Crimped |
|---|---|---|---|
| `conductor` | wire, core, drain, tube, hose | yes | yes |
| `screen` | braid or foil shield | yes | no |
| `contact` | connector contact, terminal bar, splice, shield bond | no | no |

`kind` ("core", "drain", "shield-bond") is free text; nothing branches on it.

Port values in Starlark:

```python
X10.face.1          # a port: has .net, .domain, .name, .component
X10.face            # a port group: every pin named face.*
X10["back.3"]       # same as a port
X.p == Y.q          # False for two different contacts on one net
X.p.net == Y.q.net  # compare potentials through .net
```

| Gain | Cost |
|---|---|
| Every wire end is a specific contact (harness, crimp, cut list) | Saved v0 `design.json` files no longer load; rebuild from source |
| One rule for "is this a conductor": the role | `==` between ports compares contacts, not potentials |
| Pins are objects, fewer strings | Every library `continuity=` rewritten to `links=` |

---

## CR4 · Module access: `expose` takes real objects

Commit `491badd`.

**Problem.** `endpoint` and `expose` used string references like `"X10.face"`
and `"X:face.1"`, resolved after evaluation. Typos showed up late, and the
stored records needed a resolver to read them.

Before:

```python
# inside the Connector module
endpoint("face", kind = "connector",
    contacts = {a: "X:face." + a for …})

# in the cabinet
expose("x10", at = "X10.face")
```

After:

```python
X10 = Connector(name = "X10", ITF = ITF,
    face = x10, back = back, gender = "female")
expose("x10", at = X10.face, kind = "connector")

# a child module that declares its own access
X2 = Strip(name = "X2", …)
expose("field", at = X2, kind = "entry")
```

| `at` | Contacts |
|---|---|
| `X10.face` | a component's port group; the access keeps the identity `X10.face` |
| `J1` | all pins of a component |
| `J1["1"]` or a list | those ports |
| `{"1": T1.a, "2": T2.a}` | contacts spread over several components |
| `X2` (a child module) | re-export the child's own access that carries these nets |
| omitted | reachable, but no hardware named |

Stored on the cabinet:

```json
"access": [{"io": "x10", "kind": "connector",
  "origin": {"instance": "plant/CAB-1/X10", "name": "face"},
  "contacts": [{"label": "1", "field": "loop_p", "port": "plant/CAB-1/X10:face.1"}, …]}]
```

Fields are matched to contacts by exact net, never through terminals; an
ambiguous match needs `pins = {...}`.

| Gain | Cost |
|---|---|
| No string references; a typo is an error at your line | Re-exported child modules must be assigned to a name |
| `kind` is library vocabulary, no fixed kernel list | A re-export names the child (`at = X2`), not `X2.a` |
| Viewer boundary IDs unchanged | Strips and lead ends declare their own access, so a cabinet's assembly view draws them without a layout |

Changed result: the showcase junction's `termination` reads "entry" instead of
"terminals" for directly declared contacts.

---

## CR5 · Generic Cable and Connector are component types

Commit `bc9f32b`.

**Problem.** `Cable` and `Connector` were modules containing exactly one
component (`W1/W`, `X10/X`): an extra path level, a second way to define a
part, and io nets that went nowhere.

```python
# Before
Connector = Module("@pf/generics/Connector.star")
Cable = Module("@pf/generics/Cable.star")
# paths: plant/CAB-1/X10/X:face.1, plant/W-FIELD-1/W1/W

# After
load("@pf/generics.star", "Connector", "Cable")
Connector(name = "X10", ITF = ITF, face = x10, …)   # call unchanged
# paths: plant/CAB-1/X10:face.1, plant/W-FIELD-1/W1
```

A generic cable in the graph:

```json
"plant/W-FIELD-1/W1": {
  "attributes": {"gauge": {"value": 0.5, "unit": "mm2"}, "length": {"value": 18000, "unit": "mm"}},
  "type": {"name": "pf.Cable", "schema": {"gauge": {"type": "mm2"}, "length": {"type": "mm"}}},
  "presentation": {"purpose": "8 cores, PUR jacket"},
  "part": {"kind": "cable", "spec": {"cores": 8, "jacket": "PUR"}}}
```

Additions: `conforms(value, type)` lets library functions check interfaces, and
an error raised inside a library function is reported at the caller's line.

| Gain | Cost |
|---|---|
| One way to define parts; connectivity, nodes and findings identical in all 9 examples | A generic cable or connector can't be opened as its own drawing |
| Shorter paths, fewer dead nets | Wires to a connector pin are labelled by net name (`back.fill_out`) |
| | Harness cores read `W1 · A.rtd1_p` instead of `W1 · rtd1_p` |

Kept as modules: Phoenix4, TerminalStrip, LeadEnds.

---

## CR6 · Attributes and typed aspects instead of property bags

Commit `4078b39`.

**Problem.** Three overlapping maps (`config`, `properties`, `declarations`).
`properties` mixed type name, attribute values, schema, datasheet and viewer
hints. `declarations` was never written.

```json
// Before
"config": {"n_terminals": 8},
"properties": {"component_type": "hardware.SpringTerminal", "attributes": {…},
  "attribute_schema": {…}, "datasheet": "https://…",
  "viewer": {"kind": "cable", "purpose": "…"}, "length": …},
"declarations": {}

// After
"attributes": {"n_terminals": 8, "gauge": …},
"type": {"name": "hardware.SpringTerminal", "schema": {…}, "datasheet": "https://…"},
"presentation": {"kind": "cable", "purpose": "…"},
"extensions": {"acme.cooling": {…}}
```

| Before | After |
|---|---|
| `View(kind=, purpose=, lens=, draw=)` | `Presentation(…)` |
| `Component(…, properties = {…})` | `Component(…, attributes = {…})` |
| `Component(…, prefix = "W")` | removed (nothing read it) |
| module `config()` values in `config` | same values, in `attributes` |

| Aspect | Owner | Set by |
|---|---|---|
| `part` | BOM | `Part(…)` |
| `type` | component types | `ComponentType` |
| `presentation` | viewer | `Presentation(…)`, type `purpose=` |
| `assembly`, `layout` | assemblies, harness | `Cabinet()`, `Layout(…)`, overlays |
| `mating` | connectors | `mate()`, type `mating=` |
| `requirements` | checks | `require()` |
| `extensions.lib.name` | any library | stored unchecked, name must be namespaced |

Not as planned: aspects are typed instance fields, not one nested `aspects`
object (nesting would change about 150 read sites for a shape change only). The
inspector still shows attributes for components only.

---

## CR7 · One mating model

Commit `cffa1b8`.

**Problem.** Two mechanisms: a design-level `faces` table keyed by an interface
bundle (registered by `_connector_face`), and the product's `MatingInterface`
on the instance. They could disagree.

```python
# Before
_connector_face(face_bundle, "male", x, pinout = assigned)

# After
mate(x, "male", pinout = assigned)
```

Stored on connector X10:

```json
"mating": {"face": "face", "gender": "female",
           "pinout": {"loop_p": "1", "loop_n": "2", …},
           "interface": {…}}
```

Rule: two components whose mating faces (pins named `face.*`) sit on exactly
the same nets, one male and one female, are a mated pair
(`Design::mates()`). A face that matches nothing, or two of the same gender,
simply forms no pair. Two halves whose pin allocations disagree are an
evaluation error.

| Gain | Cost |
|---|---|
| No table to keep in sync; a pair can't disagree with the wiring | Mating finding IDs changed from `bundle:…` to `mate:A+B` |
| Every example finds the same pairs with the same outcomes | A pinout swapped the same way on both halves can no longer be caught |

---

## CR8 · Overlays and provenance

Commit `dad4c57`.

An overlay is a JSON file of values that come from outside the Starlark source,
such as a measured length or a layout a tool computed. Pathfinder merges it
into the design and records where each value came from.

*Think of it as tracing paper:* the `.star` source is the drawing; an overlay is
a sheet on top that fills in or replaces a few values without editing the
drawing, and every value on the sheet carries the name of whoever wrote it.

**Why it exists.** In the abstraction ladder, solvers (cabinet autolayout,
formboard, KiCad) produce results. Those must not be hand-copied into source
and must not need a kernel feature per tool. An overlay is the one place every
external tool writes to.

### Walkthrough: a measured harness length

1. **Source says the cable is 18 m:** `length = mm(18000)` in `harness.star`.
   Provenance: authored (the default, not stored).
2. **Someone measures 17.5 m** and writes `bench.json`. Paths are relative to
   the root; `""` is the root itself.

   ```json
   {"source": "bench measurement 2026-10-01",
    "instances": {
      "W-FIELD-1/W1": {"attributes": {"length": {"value": 17500, "unit": "mm"}}}
    }}
   ```
3. **Build with the overlay.** It merges after evaluation and before
   derivation, so every check sees 17.5 m.

   ```sh
   pf build examples/stand-1/plant.star --overlay bench.json -o out/stand
   ```
4. **The graph records the source** (the inspector shows a "Provenance" table):

   ```json
   "plant/W-FIELD-1/W1": {
     "attributes": {"length": {"value": 17500, "unit": "mm"}},
     "provenance": {"attributes.length": {"origin": "overlay", "by": "bench measurement 2026-10-01"}}}
   ```
5. **The source is untouched.** Without `--overlay` the cable is 18 m again.
   Repeat `--overlay` to apply several files in order.

```mermaid
flowchart LR
  S[".star source<br/>authored"] --> E["evaluate"]
  E --> M["merge overlays<br/>--overlay a.json b.json"]
  O1["formboard export"] -.-> M
  O2["cabinet autolayout"] -.-> M
  O3["bench measurement"] -.-> M
  M --> D["derive nodes,<br/>boundaries, read model"]
  D --> C["checks / findings"]
  C --> V["design.json + viewer"]
```

| Can set | Cannot set |
|---|---|
| `attributes` (merged value by value) | instances, ports, nets, links: connectivity always comes from source or a Starlark derivation |
| `layout` of a module (replaced whole) | anything on a path that does not exist (`unknown overlay instance`) |
| `extensions` (merged) | |

| Provenance | Meaning | Status |
|---|---|---|
| authored | written in source; default, not stored | works |
| `overlay` | supplied by an overlay file | works, shown in inspector |
| `derived` | computed by a named rule, e.g. DIN 47100 core colours | in the model; nothing records it yet |

The graph checks provenance (invariant 8): an entry must name a value the
instance really has.

| Gain | Cost | Open |
|---|---|---|
| A solver's output and a hand-written `Layout(...)` produce the same records; adding a tool needs no kernel change | A design now has two inputs; a build without the overlay gives different numbers | `derived` provenance not recorded; no tool writes overlays yet |
| You can tell which values a human wrote | | |

---

## CR9 · Requirements are checks

Commit `dad4c57`.

You can state an engineering constraint in source with `require(...)`. Every
build answers it with a finding: pass, fail, or insufficient.

*Think of it as a note on the drawing,* such as "max 5 m" or "keep these two
circuits apart". Such notes are now records, and the build reports on each one,
including the ones nothing can check yet.

| | Invariant (kernel) | Requirement (check) |
|---|---|---|
| Question | Is this a well-formed graph? | Could this hardware be built as intended? |
| Example | a link joins two ports of its own component | this cable is at most 5 m |
| When broken | the build fails | a `fail` finding; the build still succeeds |
| Who decides | the kernel, always | you, per design |

### Walkthrough: `examples/cabinet-io`

```python
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("isolated", at = [temperature.p, coil.out])
require("voltage-drop", at = W103, max_percent = 3)
```

Stored on the module:

```json
"requirements": [
  {"check": "max-length", "at": ["plant/W101", "plant/W102", "plant/W103", "plant/W104"],
   "params": {"limit": {"unit": "mm", "value": 5000}}},
  {"check": "isolated", "at": ["plant/net:temperature.p", "plant/net:coil.out"]},
  {"check": "voltage-drop", "at": ["plant/W103"], "params": {"max_percent": 3}}]
```

Findings:

| Finding | Outcome | Message |
|---|---|---|
| `max-length:plant#0` | pass | every subject is at most 5000 mm |
| `isolated:plant#1` | pass | no two subjects are connected |
| `voltage-drop:plant#2` | insufficient | no check engine implements "voltage-drop", so this requirement is unverified |

A requirement nobody can check yet is never reported as passed.

| Outcome | Meaning | Example |
|---|---|---|
| pass | checked, and holds | W101 is 4.2 m, limit 5 m |
| fail | checked, and broken | limit 1 m, cable 1.2 m |
| insufficient | data or check missing | no length stated, or unknown check |
| not applicable | the rule does not apply | contact checks on an unused connector |

| Check | `at` | Passes when |
|---|---|---|
| `connected` | ports or nets | all are joined through links |
| `isolated` | ports or nets | no two are joined through links |
| `max-length` | instances | each `length` attribute in mm is at most `limit` |
| anything else | anything | never: reported insufficient |

**On the abstraction ladder:** today a requirement is checked against values
you wrote. Later a solver can target the same record: a gauge solver reads
`require("voltage-drop", …)`, picks the gauge, and returns it as an overlay
(CR8). The requirement stays the same while the way it is met changes.

| Gain | Cost | Open |
|---|---|---|
| Intent is in the model next to the hardware it constrains | A new check needs Rust code in `pf-graph/src/review.rs`; no Starlark check API | Built-in harness checks are not yet expressed as implicit requirements |
| Unverified intent is visible | `connected`/`isolated` on a whole instance reports insufficient | |

---

## CR10 · A read model for the viewer

Commit `53920ff`.

Each build adds a `read` section to `design.json`: answers the Rust side has
already worked out, so the viewer draws from facts instead of guessing from
words like `"connector"`.

*Think of it as the title block and parts list* printed next to a drawing. The
records are the truth; the title block repeats a few derived facts and is
regenerated every time the drawing is printed.

**Problem.** The viewer is JavaScript and cannot run Rust. To decide whether two
connectors are plugged into each other it compared strings:

```js
// Before · viewer/assembly.js
const paired = (access, end) =>
  access.kind === "connector" && end.access?.kind === "connector";

// After
const paired = (access, end) => PF.mated(ctx.merged, access, end.access);
// true only if design.read.mates contains a pair of the components behind both accesses
```

The read model for stand-1 (real output):

```json
"read": {
  "version": 1,
  "mates": [{"id": "mate:plant/CAB-1/X10+plant/W-FIELD-1/X1",
             "connectors": ["plant/CAB-1/X10", "plant/W-FIELD-1/X1"],
             "nets": ["plant/CAB-1/net:io.x10.fill_out", …]}],
  "instances": {
    "plant/CAB-1/X10":    {"display": "Connector",      "domains": ["electrical"]},
    "plant/W-FIELD-1/W1": {"display": "Cable",          "domains": ["electrical"], "conductive": true, "conductors": 8},
    "plant/W-FIELD-1":    {"display": "Harness",        "domains": ["electrical"], "conductors": 8},
    "plant/JB-1/X2":      {"display": "Terminal strip", "domains": ["electrical"]},
    "plant/FV-201":       {"display": "Solenoid valve", "domains": ["electrical", "fluidic"]}}}
```

| Fact | Meaning | Viewer uses it for |
|---|---|---|
| `mates` | pairs derived in CR7 | drawing two connectors face to face |
| `display` | presentation kind → part kind → assembly kind → Module/Component | the type line under each box |
| `domains` | electrical / fluidic reached by ports and io | domain filters, symbol choice |
| `conductive` | every port is a link end | available |
| `conductors` | conductor links owned | available |

How a build produces it:

1. Evaluate and validate the source; merge overlays (CR8).
2. Derive nodes, findings (CR9), boundaries (CR4) and the read model.
3. Write `design.json` and the viewer HTML with the read model inside.
4. When the file is loaded again (`--against`, a saved graph), the read model
   is ignored and recomputed, so it can never contradict the records.

```mermaid
flowchart LR
  R["records<br/>instances, ports, nets, links, aspects"] --> RS["Rust derives"]
  RS --> B["boundaries (CR4)"]
  RS --> RM["read: mates, facts"]
  R --> J["viewer (JS)"]
  B --> J
  RM --> J
  J -.->|"no longer guesses from kind strings"| X["drawing"]
```

Safety rails: the section is versioned (an unknown version is ignored); a graph
without a read model still works with the old logic; access kinds are still
displayed as the library wrote them, they just no longer decide meaning.

| Gain | Cost | Open |
|---|---|---|
| Renderers for different abstractions (harness vs cabinet) can rely on facts | `design.json` grows by one section | Most projection logic still runs in JavaScript |
| Rust and the viewer cannot disagree about what is mated | A hand-edited `design.json` must also edit `read` to change pairing | |

---

## Migration list

| Old | New | CR |
|---|---|---|
| `segment(a, b, kind=)` | `link("pinA", "pinB", role=, kind=)` | 3 |
| `continuity = [("a","b","terminal")]` | `links = [Contact("a", "b", kind = "terminal")]` | 3 |
| `endpoint(...)` | removed; `expose(io, at = <value>)` | 4 |
| `expose("x", at = "X10.face")` | `expose("x", at = X10.face, kind = "connector")` | 4 |
| `Module("@pf/generics/Cable.star")` | `load("@pf/generics.star", "Cable")` | 5 |
| `View(...)` | `Presentation(...)` | 6 |
| `Component(properties=, prefix=)` | `Component(attributes=, type=, purpose=)` | 6 |
| `_connector_face(bundle, gender, x)` | `mate(x, gender)` | 7 |
| saved v0 `design.json` | rebuild from source | 3 |

## Not done, or done differently than planned

- Aspects are typed instance fields plus `extensions`, not one nested `aspects`
  object (CR6).
- `derived` provenance is in the model but nothing records it (CR8).
- New checks need Rust; no Starlark check API (CR9).
- Built-in harness checks are not expressed as implicit requirements (CR9).
- The viewer still computes most drawings in JavaScript (CR10).
- Phoenix4, TerminalStrip, LeadEnds remain modules (CR5).
- Parked and untouched: the software domain, module vs "system" naming,
  Zener/KiCad PCB integration, cross-boundary simulation.

## Verification

Clippy clean, all Rust tests pass, 47 viewer model and 57 browser tests pass.
All nine examples keep identical ports, connected nodes and findings compared
with the base commit, apart from the flattened paths (CR5) and renamed mating
finding IDs (CR7).
