# Implementing kernel v2

The contract is [kernel.md](kernel.md); the evidence is the [paper set](README.md).
This is the order of work, what each step touches, and the one test that says
the kernel is done. v1 stays in the tree, untouched and building, until step 9
deletes it; every step before that adds beside it.

## The finish line

The kernel is done when every example in `examples/` and every fixture in
`pathfinder/tests/fixtures/` builds under v2 and produces the same nodes as
under v1. "Same" means: for every node, the same set of (component, pin)
pairs, after mapping v1's cable-component ports to v2's core-component ports
(`W1:A.3` becomes `W1/3:a`). The conformance test does that mapping with one
rule table and fails on any other difference. Boundaries are compared the
same way where v1 had access declarations.

The v1 side is a binary built from a pinned commit of main (`8063e20`, the
PR #2 merge), not a second pipeline inside the new evaluator. CI built it
once into a cache and the test ran both binaries over the same sources.
Since 30 October the v1 build is gone: each case's nodes and boundaries are
frozen as goldens in `pathfinder/tests/conformance/`, written from a tree
that still matched v1, and regenerated with `PF_UPDATE_GOLDEN=1`.

## Steps

### 1. `pf-ir`: the three records

New crate, no dependencies beyond serde. Target under 700 lines including
tests.

- `Instance`, `Port`, `Net` as in kernel.md; `Design { version: 2, root, instances, ports, nets, types }`. `Port.net` is the module-owned net; a component-owned net lists its ports; `types` is an opaque table keyed by type name.
- `Design::validate`: the four invariants.
- `Design::nodes`: union-find over every net, whoever owns it; a net with `when` is rejected in v2.
- `Design::boundaries`: per module, per io field, inside and outside port sets.
- `Provenance` per attribute: `authored` (default, not stored), `input {source}`, `derived {tool}`.
- Aspects: `BTreeMap<String, serde_json::Value>`; the kernel checks the key is a known name or contains a dot.
- Diff of the three records between two designs (port of `diff.rs`, reduced).
- Hand-built unit tests for each invariant, for nodes through n-ary nets, for boundaries with several inside ports.

Deliberately absent: links, access, mating, layout, symbols, representations, overlay, read model, review.

### 2. `pf-assemblies`: the typed layer above the kernel

- `enum AssemblyKind { Board, Cabinet, Harness, Skid }`, `enum Domain { Electrical, Fluidic }` with `TryFrom<&str>` and serde as lowercase words. `#[non_exhaustive]`.
- Shared aspect types with `TryFrom<&Value>`: `Part`, `Assembly`, `Presentation`, `Mating`, `Requirement`, and `Finding` with its four outcomes.
- Mates derivation moves here from `pf-graph/src/mating.rs`, rewritten over component-owned nets (design 06), because the viewer draws from it. No check engine is part of this PR; checks are a later, optional layer ([checks.md](checks.md)).

### 3. `pf-eval` emits v2

The largest step. The Starlark surface changes as kernel.md says; the module
loader, interface typing, config and `Module()` machinery stay.

- Remove builtins: `link`, `expose`, `mate`, `Layout`, `Board`, `Cabinet`, `Harness`, `Skid`, `Presentation`, `symbol`, `representation`, `require`. Those that survive do so in std as `aspect(...)` calls.
- Add builtins: `net(domain, name)`, `Component(name, pins, nets, type, attributes, aspects)`, `aspect(name, value)`, `NotConnected`, `check`, `warn`, `error`.
- Naming by assignment for nets, interface instances, io and config, read from the top-level assignment in the syntax tree (see [decisions.md](decisions.md)), exactly Zener's rule. Explicit name wins; unnamed net is an error; duplicate names in one module are an error; inference inside a function or loop is not attempted, and the error says to pass a name. Components and modules keep an explicit `name`.
- Io is a map of field path to net; the parent's net is used when passed, else a fresh module-owned net. Bundles are gone. Each field is its own net.
- `NotConnected()` on a pin marks the port's fresh net as deliberately open. An unmarked open pin gets a fresh net as in v1; reporting it is the interface check bucket's job, later.
- Provenance is written for every attribute (`authored` omitted, `derived` when a tool writes one). No `--input` path yet; `overlay.rs` is not carried over.
- `pf-eval` depends on `pf-ir` and `pf-assemblies`, and no longer on `pf-graph`.

### 4. std and the hardware library

- `components.star`: `ComponentType(pins, nets, attributes, part, model, device, mating, presentation, doc)`. `Conductor`, `Screen`, `Contact` are gone; a net is a list of pin names.
- `generics.star`: `Connector` is a component type with a mating aspect and one net per contact. `Cable` becomes `@pf/Cable.star`, a module of `pf.Core` components, each with colour, gauge, length; a screen is a `pf.Screen` child and the drain a core, joined by module nets at each end (design 03).
- `harness.star`: `CableType` produces a module constructor the same way.
- `assembly.star`: `Board()`, `Cabinet()`, `Harness()`, `Skid()` call `aspect("assembly", {"kind": …})`. `routing.star` is deleted. `specs.star` becomes the mating aspect's authoring helpers; `terminations` is dropped.
- `symbols.star`, `representations.star`: write the presentation aspect; the kernel no longer validates path data, the viewer does.
- `libraries/hardware/*.star`: every `links =` becomes `nets =`, chained contacts become one net (design 02), `TerminalStrip`, `LeadEnds`, `Phoenix4` lose `expose` and `mate`, `process.star` gains `Tee` and the tank's volume net (design 10).
- Examples: delete every `expose`, `mate`, `Layout` and `_connector_face`. `branched-harness` and `layout-placements` keep their geometry in formboard and layout files beside their sheets for steps 7 and 8, as do `harnessing` and `stand-showcase`, and build without it until then.

### 5. Viewer, schematic view

- The viewer reads IR v2 (`instances`, `ports`, `nets`, `types`) plus a `derived` section (nodes, boundaries, mates) that `pf build` writes.
- Schematic view and inspector work on v2; internal connections come from component-owned nets, n-ary (the spine code already handles a node of several pins). Loom and Assembly (now Layout) views are disabled until step 7 gives them their files; the BOM reads `part` aspects and `types`.
- `model.test.mjs` and the schematic parts of `app.test.mjs` updated; the loom and assembly tests are skipped with a note, not deleted.
- This keeps main usable end to end at every merge instead of carrying two pipelines in one evaluator.

### 6. Conformance

- `pathfinder/tests/conformance.rs`: builds every example and fixture with a v1 `pf` built from the pinned main commit and with the new `pf`, maps v1 port ids by the rule table, and compares node sets and boundary sets.
- Reject fixtures: each v1 reject case either still rejects (invariants) or becomes a finding (later, a check), and the test says which.
- This is the gate for merging this PR. CI builds the pinned v1 once and runs it.

### 7. `pf-harness` reads a formboard file

- Done, 10 October. What was settled while writing it is in [decisions.md](decisions.md), "Found while writing the harness crate".
- `*.formboard.json` beside the sheet: nodes, segments with lengths, optional `carries` override.
- Done first: what was agreed for O10 in [decisions.md](decisions.md). An instance says it is a conductor with the `conductor` aspect, std states it through `ConductorType` and `Conductor()`, and `pf_assemblies::conductors` is the one function the viewer, `pf connections` and this crate read. `presentation.draw` is only a drawing override again.
- Derives carries from the segment tree, routed length per wire, cut list, segment contents; checks cut length against routed length; reports unrouted wires as insufficient (design 04).
- `pf cutlist` and `pf connections` move here.
- The `layout` aspect and `route_summary` are deleted.

### 8. `pf-cabinet`

- Done, 12 October, except the autolayout. What was settled, and why the autolayout waits, is in [decisions.md](decisions.md), "Found while writing the cabinet crate".
- `*.layout.json`: enclosure, rails, ducts, placements by instance path (design 12).
- Derives rail fill, estimated wire length with provenance `derived`, panel drawing data; checks estimated against authored length. This is the first customer of the attribute input path, which is built here, not before.
- A trivial autolayout: bus order on one rail, io order on the other.

### 9. Viewer, loom and assembly views

- Done, 14 October. The Assembly and Loom drawings came back on 12 October with no test skipped; see [decisions.md](decisions.md), "Found while bringing the drawings back". The adapter went on 14 October; see "Removing the adapter".
- Assembly and loom views read the formboard and layout files when present and draw boundaries from the derived section; the skipped tests from step 5 come back.
- Browser tests run with `PF_BROWSER` where Playwright cannot install Chromium.
- The adapter is removed. `PF.read` is gone: the viewer indexes a build as `pf build` writes it, and the drawings read nets, nodes, conductors and boundaries directly. The model tests that fed v1-shaped fixtures are written as v2 builds.

### 10. Delete v1

- Done, 12 October. The conformance test was kept; see [decisions.md](decisions.md), "Deleting v1". On 30 October its pinned v1 build gave way to node-set goldens; see "Direction after kernel v2", H2.
- Remove `pf-graph`; `pf-cli` and tests depend on `pf-ir`, `pf-assemblies`, `pf-harness`, `pf-cabinet`.
- `docs/kernel.md` is replaced by `docs/v2/kernel.md`; `module-boundaries.md` is deleted; `kernel-v1-review.md` and `goals-in-my-words.md` move to `work/archive/`; the implementation reference in `pathfinder/README.md` is rewritten for the new surface.
- IR version 1 files no longer load; the message says to rebuild from source.

### 11. Checks, later and optional

After the kernel, the layout crates and the viewer: the three buckets of
[checks.md](checks.md) as separate crates, starting with the interface
bucket (ERC-like) and a generic port-level `accepts` engine for the
manufacturing bucket. Pathfinder works without any of them installed. Not
scheduled.

## PR boundaries

This PR carries steps 1 to 6: the kernel, the typed layer, the evaluator,
std and the library, the schematic viewer on v2, and the conformance gate.
At its end v2 produces the same nodes as v1 for every example, the viewer
draws v2 schematics, and v1 still builds beside it. Steps 7 to 10 are two
follow-up PRs: layout crates with the loom and assembly views (7, 8, 9),
then deletion (10). Each step is one commit here, as v1 was.

Status, 10 October: steps 1 to 6 are done on this branch. Steps 3 and 4 are
one commit, because the evaluator's tests need `Net`, `Cabinet()` and
`ComponentType`, which are std now, so neither is green without the other.
The conformance gate passes for all nine examples and four fixtures. What
was settled while coding is in [decisions.md](decisions.md), under the three
"found while" entries.

The six commits were reviewed the same day; the findings and what each asks
for are in [review-steps-1-6.md](review-steps-1-6.md). CI ran on the
implementation for the first time with that push and passed, including the
pinned v1 build and its cache. The two small fixes it left for this PR are
done:

- `termination` is gone from `ContactSpec`, from std's helper and from the
  two library families that stated it.
- `Design::index()` in `pf-ir` gives instances by path, built once; node
  derivation, `Finding::new` and `pf connections` look owners up through it.
  It is a borrowed view and not a cache inside `Design`, because the records
  are public vectors and a cache would go stale on the first edit.
  `Design::instance` stays as a single scan for a single lookup.

## What is off between this PR and the follow-ups

| Feature in v1 | State after this PR | Comes back with |
|---|---|---|
| Assembly view | back | done |
| Loom view | back | done |
| Mating and contact-fit findings | verified again, by `pf-checks`; which wire is in a cavity is read from the contact's own net | done |
| `connected`, `isolated`, `max-length` requirements | verified again, by `pf-checks` | done |
| `--overlay` | gone | not planned; a tool's derived values arrived with step 8, values from outside the build are not built |
| Routed lengths in `pf cutlist` and `pf connections` | back, from the formboard | done |
| Findings in the validation-review and mated-pair examples | the same as v1, message for message | done |

## Risks

- **Naming by assignment** only sees top-level assignments. The library uses
  loops and comprehensions for terminals and cores; those keep explicit
  names, and the error for an unnamed net must point at the construction.
- **Cable as module** changes every path under a cable, every golden file,
  and the viewer's tree. The conformance mapping is small, but the goldens are
  regenerated, not diffed.
- **Loom and assembly views are dark** between this PR and the layout PR.
  The schematic view, inspector, BOM and validation keep working on v2.
- **Mates on n-ary nets.** A connector with a net that joins more than two
  ports (a shorting link in a housing) must still mate; the derivation keys
  on face ports, not on net arity.
