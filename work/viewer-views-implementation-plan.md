# Connectivity, Assembly, BOM, and Validation implementation plan

Date: 2026-09-10

Status updated 2026-09-18: stages A–E are committed; F (scoped Validation) and
G (migration cleanup) are implemented in the working tree and verified. Product
feedback is still welcome; implementation completion does not record acceptance.
The original stage contracts and implementation history remain below.

See the [Validation walkthrough](../examples/validation-review/README.md) for the
working proof and the [decision inventory](README.md) for other candidates.

## 1. Product decisions and scope

The user should be able to ask four questions at any level of the design:

| View | Question | Primary representation |
| --- | --- | --- |
| Connectivity | What connects to what? | Logical module IO and electrical/fluidic connectivity |
| Assembly | What physical objects connect or are arranged here? | Equipment, physical endpoints, harnesses, and authored layouts |
| BOM | What hardware and material does this scope contain? | Scoped part/material table |
| Validation | What was checked here, and what remains unresolved? | Scoped findings, coverage, and diagnostics |

Connectivity and Assembly are always selectable, including when Assembly has
insufficient data. BOM and Validation are also available at every scope. Absence of information produces an informative state inside the
chosen view; it never hides a view control or silently selects another view.

Replace the Lens selector with two independent Domain toggles: **Electrical**
and **Fluidic**. Both active means the combined display; there is no third Mixed
or System overview option. Domain selection filters presentation, not graph data
or trace computation.

System overview becomes a location in the hierarchy, not a separate lens. The
root's Connectivity view shows logical relationships. Its Assembly view shows
physical interconnections. A harness is an assembly body in parent Connectivity
and a connecting bundle in parent Assembly. Opening the harness shows its own
contents in the currently selected view.

3D/CAD integration is deferred. Preserve shared identities and the view-provider
boundary so it can be added later; do not add a nonfunctional 3D control now.

### Explicit non-goals

- No electrical graph replacement, new net semantics, or second hardware model.
- No lengths, scale, or real route proportions in the system Assembly overview.
- No requirement to author a Loom layout to draw a system harness bundle.
- No CAD editor, PCB importer, source writeback, or drag-to-author workflow in
  the first increments.
- No automatic promotion of internal PCB connectors onto a cabinet boundary.
- No giant drawing that embeds every cabinet, loom, and PCB layout at once.

## 2. UX contract

### 2.1 Persistent controls

The final toolbar has this structure (illustrative, not a pixel specification):

```text
STAND-1 / CAB-1

[ Connectivity | Assembly ]   [ BOM ]   [ Validation ]
Domains: [ Electrical ✓ ] [ Fluidic ✓ ]

Assembly · Cabinet layout
```

Connectivity/Assembly is a labelled, two-segment control, not an unlabelled
on/off switch. It remains visible and enabled on every scope, in report views,
and during missing-data states. BOM and Validation are peer destinations next
to that pair; do not put them inside the binary toggle.

Exactly one view is active. When BOM or Validation is active, neither drawing
button claims to be the displayed view. Remember the last drawing choice for a
return-to-drawing action; clicking either drawing button explicitly opens it.
Do not display separate conflicting active states for a report and a drawing.

Use actual buttons with accessible names and active state (`aria-pressed`),
grouped under View. Domain buttons form a separate multi-select group with their
own pressed states. Support keyboard activation, visible focus, touch-sized hit
areas, and narrow-screen wrapping. Selection must not depend on colour alone.

Keep the breadcrumb and active view label visible. The content subtitle may say
System interconnections, Loom layout, Cabinet layout, or Board layout. These are
descriptions of the Assembly representation being shown, not additional global
view switches. Replace help text and legends that currently call domain choices
lenses or call the mixed state System overview.

Do not expose BOM/Validation buttons until their respective implementations are
usable. Their eventual availability at every scope is part of the architecture,
not a reason to add inert controls in the first UI increment.

### 2.2 Navigation and persistence

- Keep the active view and Domain set while navigating into or out of any scope.
  Entering a cabinet must not reset Fluidic or switch Assembly to Connectivity.
- Keep the selected object and active trace when switching views or domains.
  Entering a scope may select the opened instance as today, but preserves trace.
- Cache drawing pan/zoom by `(scope, drawing, domain mask)`; retain report scroll,
  sort, and expansion separately. Do not share one canvas viewport with tables.
- Default a new document to Connectivity with both domains active. This gives a
  predictable initial state. Explicit authored legacy lens defaults can seed the
  initial domain set once; subsequent navigation must not apply defaults again.
- User choices persist during live reload. Local-storage preferences may be
  supported defensively, but unavailable storage must not break the viewer.
- The entire navigation tree remains the design hierarchy. Filtering a drawing
  must not remove ancestors or make other scopes unreachable.
- Deleted selections fall back to the nearest surviving owner; deleted scopes
  fall back to the nearest surviving ancestor. Explain removed trace seeds and
  handle current versus previous snapshots explicitly.

Every existing navigable scope is covered, including root, nested module, and
assembly. Define behavior for leaf instances too: if opened as a scope, their
Connectivity view shows the component and its ports, BOM contains its own part,
Validation shows relevant findings, and Assembly uses an available representation
or a missing-data state. A component must not disappear because it has no children.

### 2.3 Domain truth table

| Electrical | Fluidic | Result |
| --- | --- | --- |
| On | On | Both domains |
| On | Off | Electrical content |
| Off | On | Fluidic content |
| Off | Off | No domain-specific content; retain neutral physical context |

Allow both off. Turning off Electrical must never silently enable Fluidic. Show
"No connection domains selected" with the same nearby toggles. Preserve trace
and selection while they are hidden; restoring a domain restores their display.

Different views need a precise interpretation of the same filter:

| View | Domain filtering | Context that stays visible |
| --- | --- | --- |
| Connectivity | Filter ports, connections, and domain symbol parts; omit objects relevant only to disabled domains | Domain-neutral objects, enclosing scope, navigation, inspector |
| Assembly | Filter domain-specific contact details, wiring/flow overlays, and trace overlays | Physical arrangement and neutral hardware/bundle bodies, including disabled-domain hardware as context |
| BOM | Filter physical part instances by domain relevance before aggregation; shared parts count once | Domain-neutral/unclassified material and unfiltered scope totals |
| Validation | Filter the findings table by associated domains | Full-scope verdict, coverage, and neutral/unclassified findings |

In Assembly, domains should not make a multi-domain valve become two separate
objects or move placed hardware. A disabled connection domain is visually quiet;
its physical housing still occupies space. Both off therefore gives a physical
context view, not a misleading empty installation. This asymmetry with the
Connectivity diagram should be explained in concise help text.

Derive relevance from actual ports, segments, containment, and typed check
subjects. Never infer it from object names. Domain-neutral means not classified
by current graph evidence, not a third user-selectable domain. A bolt or enclosure
does not disappear because both connection domains are disabled.

Domain filtering must not alter quantities, check results, or electrical nodes.
Report visible counts separately from full-scope counts. A filtered Validation
table can never turn a failing scope into a passing scope.

### 2.4 Missing and partial Assembly data

Represent availability as `ready`, `partial`, or `unavailable`, with a reason and
provenance. Do not overload an empty list to mean both an empty assembly and an
unsupported representation.

Examples:

- "No cabinet layout has been authored." Keep Assembly selected and offer
  "Open Connectivity" as an explicit action.
- "System interconnections · schematic arrangement." Generated orthogonal
  routes show physical endpoint relationships without claiming real geometry.
- "Some external interfaces have no physical endpoint declaration." Show known
  hardware plus clearly generic interface endpoints; preserve missing connections.
- "Board layout not available." Do not display its circuit graph as a board layout.
- "No parts recorded in this scope" and "No checks recorded for this scope" are
  valid BOM/Validation states, not reasons to remove the views.

Capability and content are separate: filtering all applicable content produces a
filter state, not "layout missing." A failed layout operation produces a render
error with retry/fallback actions, not an absence-of-data claim.

## 3. Original implementation and required migration

The following records the 2026-09-10 baseline and migration contract. Stages
A–G now implement it; this table is not a list of remaining tasks.

The relevant code was:

| File | Current responsibility | Planned change |
| --- | --- | --- |
| `pathfinder/viewer/app.js` | Scope, selection, trace, lens/view maps, rendering dispatch | Explicit shared view/domain state, provider dispatch, scoped viewport/report state |
| `pathfinder/viewer/model.js` | Indexing, `project`, `projectLens`, symbol choice, Loom projection, finding helpers | Domain-set filtering, boundary/read models, separate logical and physical projections |
| `pathfinder/viewer/schematic.js` | ELK layout, symbols, logical and physical conductor strokes | Connectivity renderer with explicit domain inputs; reusable layout/hit primitives |
| `pathfinder/viewer/loom.js` | Authored harness route envelopes and trace overlays | Assembly layout provider using shared controls/selection |
| `pathfinder/viewer/inspector.js` | Component previews, pin tables, findings | Boundary selection, resolved contact groups, report selections |
| `pathfinder/viewer/index.html` | Toolbar, canvas, inspector, styling | Persistent view/domain buttons and accessible diagram/report content hosts |
| `pathfinder/crates/pf-graph/src/endpoints.rs` | Authoritative exposure resolution and validation | Supply resolved boundary data to offline viewer; address tested model gaps only |
| `pathfinder/crates/pf-cli/src/lib.rs` | BOM/connections exports and embedded viewer assets | Embed new modules/read models; reuse report semantics |
| `pathfinder/crates/pf-graph/src/review.rs` | Generic engineering findings | Structured finding subjects/domain/coverage where needed |
| `pathfinder/crates/pf-harness/src/lib.rs` | Harness route/length checks | Keep findings authoritative and consistently scoped |

Original pitfalls addressed by the migration:

1. `activeView()` only accepts Loom for eligible scopes and otherwise falls back
   to Schematic. This conflicts with the always-selectable Assembly requirement.
2. `renderViewChoice()` hides the control when only one drawing is available and
   hides domain controls in Loom. Replace these capability-based control rules.
3. `lensByScope` and `defaultLens` can change domain presentation during navigation.
   Separate one-time legacy defaults from persistent explicit user state.
4. `project()` deliberately prevents assemblies from folding into ordinary
   connections. Preserve that behavior for Connectivity; add a physical Assembly
   projection rather than relaxing folding globally.
5. `selectConnection()` follows every potential in an edge. Physical harness
   selection must select the assembly and preserve an existing trace instead.
6. Projected edge IDs are ordinal (`edge:...`). They are unsuitable as stable
   identity across domain filters, views, rebuilds, and comparisons.
7. `findingOwner()` parses IDs with string splitting. Net, bundle, port, segment,
   and instance identifiers need their actual indexes for reliable report scope.
8. The current verdict helper treats any nonempty set without fail/insufficient
   as pass; an all-not-applicable set needs its own coverage-aware report state.

## 4. Architecture and data contracts

### 4.1 One shared viewer state

Use an explicit state model, conceptually:

```text
scope: instance path
view: connectivity | assembly | bom | validation
lastDrawing: connectivity | assembly
domains: set of electrical/fluidic
selection: stable graph object or scoped presentation reference
trace: seed references + current/previous snapshot + resolved graph IDs
comparison: baseline/current and visibility options
viewportByDrawing: map
reportStateByScope: map
```

Selection and trace are separate. Selecting hardware, an endpoint group, a BOM
row, or a finding does not trace all its nets. Only a contact/net/trace action
changes the followed potential. Keep the existing pin-table behavior where
following a row leaves the component details open.

Retain one state transition path for navigation, view change, domain change,
selection, and reload. Each renderer consumes state and sends actions; it must
not directly update the toolbar or mutate global selection.

Cache keys include design generation, snapshot, scope, view/provider, and domain
mask. Async layout results must pass the existing render-generation check before
modifying either the canvas or status text.

### 4.2 Rendering providers

Use a small explicit dispatch module, not a general plugin framework:

```text
Connectivity -> logical projection -> schematic renderer
Assembly     -> capability/provider selection -> overview/layout/missing renderer
BOM          -> scoped material rows -> table renderer
Validation   -> scoped findings/coverage -> table renderer
```

Each provider returns a consistent description of capability, provenance, visible
content, hidden-domain counts, selection references, and missing-data reasons.
Scope/view labels and legends belong to the shell, not individual renderers.

An authored/imported layout takes precedence over a generated system
interconnection overview where it is supported. Provider selection depends on
available representation data and the objects being depicted, not merely a
hard-coded Cabinet/Harness/Board switch. Do not label a generated cabinet
interconnection diagram "Cabinet layout." Distinguish partial system access from
the absence of component placement.

Move pan/zoom, SVG activation, orthogonal route helpers, and endpoint drawing
primitives only when they actually have two consumers. Avoid rewriting the
existing schematic renderer just to introduce provider dispatch.

### 4.3 Resolved boundary data for offline use

The committed `endpoint(...)` / `expose(...)` declarations are authoritative
metadata; the contract (`docs/module-boundaries.md`, deleted with kernel v1) remains the authoring API.

The offline browser cannot directly call Rust's `Design::external_interfaces()`.
Prefer serializing a versioned, derived viewer read model from that resolver,
separately from authored graph records. Generate it for both current and previous
snapshots during CLI build and watch. Reuse one resolver/cache across scopes to
avoid repeatedly indexing the entire design. Never merge snapshots before
resolving boundary mappings.

The read model needs:

- Display scope and stable boundary-access identity.
- Original endpoint identity `(instance, group)` when known.
- Access kind at this particular boundary (for example entry), independent of
  the physical termination kind inside it (for example terminals).
- Relative IO fields, exact net IDs, actual physical port IDs, and contact labels.
- Full group contacts for inspection, including contacts outside the exposed IO
  subset; distinguish wired, unassigned, and not-exposed contacts.
- Mapping back to the original owning components, never copied hardware records.
- Provenance and unresolved/generic endpoints when no physical target is known.

A boundary access without a physical endpoint needs its own stable scoped ID;
`endpoint: null` is not an identity and must not merge all generic entries.
Multiple IO associations to one connector can be grouped by physical identity,
but differing entry descriptions at different boundaries remain distinct.

When rebuilding legacy JSON without exposures, retain generic logical endpoints
with an explicit unspecified-access state. Do not invent a connector from nearby
nets or transitive potentials. Previously exported HTML remains self-contained;
new exports carry the new bootstrap data and viewer assets together.

### 4.4 Stable presentation identities

Use structured keys derived from scope, source snapshot, physical owner, endpoint
references, and member graph IDs. Avoid list positions and generated DOM IDs as
selection identities. Layout-only branch points have presentation IDs and never
become electrical junctions in the graph.

For comparison, retain current and previous boundary membership independently.
A removed connector must resolve to its old ports. A changed pin assignment must
not use the current connector position to identify a previous trace.

## 5. Connectivity and Domain migration

Refactor `projectLens()` into an explicit Connectivity projection accepting a
domain set. Keep a compatibility adapter temporarily for old tests and metadata.

Legacy mapping:

| Old value | New meaning |
| --- | --- |
| `overview` | Electrical and Fluidic enabled |
| `electrical` | Electrical enabled |
| `fluidic` | Fluidic enabled |
| `schematic` drawing | Connectivity |
| `loom` drawing | Assembly, using authored Loom provider |

The Connectivity projection continues to group module IO by logical fields.
Physical boundary declarations must not silently regroup it by connector. Named
cables may keep their existing connection depiction inside detailed schematics;
this plan does not require reversing established conductor folding.

Keep electrical and fluidic symbol representations independent. When both are
enabled, combine the relevant symbol parts within the same physical identity
frame. Define lookups by domain rather than requiring a third "mixed" symbol.
Preserve explicit legacy overview/default symbol overrides through the adapter.

Resolve the existing electrical-colour inconsistency deliberately: the proposed
default is that authored wire colours remain visible in Connectivity whenever
Electrical is enabled, including the combined view. Logical connections remain
thin/dashed; bundles use a neutral aggregate treatment. Fluidic styling retains
its own domain semantics. Trace and comparison use independent outlines so
switching a domain does not erase material or change information.

The Rust `View(lens=...)` metadata remains valid during this migration. Do not
require every source design to change at the same time as the UI. Document a
future domain-set authoring option only if authors need it; it is not required
to deliver the toggle controls.

## 6. Assembly system overview and endpoint interaction

### 6.1 Boundary rendering before harness bundles

First add selectable boundary points to equipment in Assembly, keeping existing
Connectivity output stable. Render one connector access group for all logical
interfaces using it. Split one logical interface across distinct physical groups
where the declarations say so.

Use separate representations for connector, terminals, entry, leads, pads, port,
and generic interface. Keep visual treatment compact and consistent with current
orthogonal drawings. No geometry implies a measured cable length.

Clicking a connector access selects its endpoint group and shows the associated
physical contact table. If a single physical component owns the group, integrate
its existing preview/details. If the group spans components, as a strip does,
show the grouped contact table with links to its owners.

For a cabinet entry backed by internal terminals, clicking the entry opens the
entry's table and identifies those terminal contacts. It must not imply that the
terminal strip is mounted on the wall. For open leads without recorded hardware,
show IO/net rows and unknown physical terminations rather than fabricated ports.

Show two mating halves only when the graph establishes that relationship. Being
on the same net is insufficient evidence of a mated pair. Keep both halves
individually selectable and label their actual owners. Endpoint kind alone does
not assert mating compatibility or pass validation.

### 6.2 Harness projection

Add a dedicated harness display object to the parent Assembly projection:

```text
harness owner -> boundary ends -> branch/trunk display sections
                                -> exact carried segment/port/net membership
```

Contract the harness's internal connectivity only for drawing. Retain its real
instance identity, child hardware, endpoint groups, and graph segment IDs. Each
visible end references the external equipment's access point and the harness's
own connector/lead end where known.

Resolve membership using the harness subtree and actual authored conductor and
contact segments. Do not use the entire system's transitive potential to infer
which route belongs to a harness; shared returns and terminal strips would leak
membership between unrelated branches.

Use ordinary ELK/orthogonal layout for equipment and bundle branches. A simple
two-ended harness becomes one route. A multi-ended harness uses an internal
layout scaffold for branches and one shared assembly identity. Separate harnesses
between the same equipment remain separate carriers. A self-returning harness,
free end, splice, or parallel cable must not be discarded by a two-terminal-only
folding rule.

Overview branches describe grouping and endpoint relationships. If no physical
route is authored, their positions are schematic. Reuse actual route membership
when available, but do not project authored length proportions into overview
geometry. Never infer electrical joins from visual trunk intersections.

Partial data must remain honest: draw known endpoints and the declared harness
body, identify unknown branch membership, and avoid asserting a specific traced
route where the graph does not establish one. Ordinary IO-only links stay generic
connections; drawing them between two cabinets must not invent a harness.

### 6.3 Interaction and tracing

| Action | Required behavior |
| --- | --- |
| Click a harness body/label | Select its assembly, preserving the active trace |
| Double-click a harness body/label | Enter that assembly in Assembly, preserving trace |
| Click a connector/entry | Open its endpoint/component details, preserving trace |
| Select a contact-table row | Follow that potential while retaining the details table |
| Switch Connectivity/Assembly | Preserve selected graph identity and followed potential |
| Disable a traced domain | Hide its overlay, retain trace, show hidden-trace status |
| Return to a parent scope | Highlight only the bundle sections carrying followed members |

A trace is the existing followed electrical potential, which can branch. Do not
present it as a unique source-to-destination route or as device behavior across
components lacking declared continuity. On multiple followed conductors, provide
a bounded overlay/count treatment rather than expanding an unreadable rainbow.

Single-click handlers must be safe as the first click of a double-click. Never
route harness-body activation through `selectConnection()` and thereby replace a
single trace with every potential in the harness. Provide an explicit Open action
for keyboard/touch users; double-click is a shortcut, not the only navigation.

## 7. Detailed Assembly providers

### Harness Loom

Move the existing `PF.loom()` / `PFLoom` behavior behind Assembly dispatch. Keep
authored placements, route sections, breakout markers, and selected conductor
colours. Remove its ownership of global lens/view controls. Domain filtering and
missing-layout behavior follow the common UX contract.

### Cabinets and general 2D assemblies

Start with existing Layout placements and component representations where their
semantics suffice. Render actual component identities and exposed access points;
do not automatically position hardware by net connectivity and call it authored
cabinet placement. Support placement-only layouts without requiring artificial
harness sections or triggering harness-only checks.

Use explicit coordinate units, origins, and orientation. If cabinet/board needs
exceed the existing Layout contract, introduce a small separate placement schema
or versioned extension with validation; do not reinterpret harness routing fields.
Rendering coordinates remain independent of material lengths.

### PCB layout

Initially provide the shared capability/missing-data behavior and a test fixture
with bound physical pads/contacts. A real imported board needs stable component,
pad, track, layer, unit, and source-revision mapping. Do not substitute circuit
edges for copper tracks. Layer controls belong within an actual board layout
provider and are distinct from Electrical/Fluidic Domain toggles.

PCB/CAD import and full layout rendering are a later bounded feature. The view
and inspector contracts must not depend on its availability.

## 8. BOM at every scope

Scope means the selected instance and its subtree. Default to an inclusive
roll-up so the root answers what the whole system contains and a module answers
what that module contains. Preserve assembly ownership for expandable grouping.

Reuse the CLI's established grouping by full part metadata and retention of
instance paths. Its current output groups by nearest owning assembly; filtering
only rows whose assembly equals the selected path would omit nested assemblies.
Refactor a reusable scoped report model or derive an inclusive roll-up from that
same instance-based logic. Keep existing CLI output compatible unless explicitly
versioned. Test viewer/CLI parity on equivalent scope and filter settings.

Rules:

- Count each physical part instance once. Endpoint proxies, logical IO bundles,
  and expanded contacts never add quantities.
- Do not count a harness as both an invented purchased item and all its material.
  If an instance explicitly has Part metadata, count that recorded part; document
  how a future purchased-assembly versus exploded BOM policy would work.
- Apply Domain relevance to instances before grouping. A dual-domain component
  appears once when either relevant domain is active.
- Keep unclassified/mechanical material visible and identify it as such.
- Preserve missing quantities/lengths; never substitute zero or infer cable cuts
  from diagram geometry. Count cores and cables according to existing BOM rules.
- Selecting an aggregate row opens a constituent list. Selecting a constituent
  updates the shared inspector. An explicit Locate action navigates; an ordinary
  row click must not unexpectedly change scope or view.
- Provide scope-relative tags, quantity, part/specification, material total where
  authored, and source instance links. Sorting and CSV export use the same rows.
- Comparisons derive current and previous quantities separately and show deltas;
  never sum the union graph as if removed hardware still exists in the current BOM.

## 9. Validation at every scope

Reuse findings from the authoritative Rust review engines. The browser presents
results; it does not independently rerun engineering rules with different logic.

Resolve each finding's subjects through indexes of instances, ports, segments,
nets, bundles, and route references. Include a finding when a subject is inside
the selected subtree. For checks across two assemblies, show it in both affected
scopes with external context, and count it only once in their common ancestor.
Some assembly-level checks affect descendants even when the current `at` list
names only the assembly: add structured affected-subject/coverage metadata where
needed rather than relying on prefix guesses to distribute them to every child.

Separate engineering findings, source/graph diagnostics, and build freshness:
invalid source may prevent a new graph from being produced. In watch mode, keep
the last good design visibly stale and surface the failed build without reporting
its old validation results as current.

Show these distinctions:

- Failed checks.
- Insufficient information.
- Passed checks.
- Not-applicable checks.
- No applicable checks / no recorded coverage.

An all-not-applicable set is not a passed design. A pass summary is qualified as
passing the recorded applicable checks, not a universal validation guarantee.
No authored layout can result in insufficient routing information rather than a
claim that routing is valid.

The summary always describes the full scope and snapshot. Domain and outcome
filters only narrow the table and visible counts; show hidden failures/unresolved
items and an action to reveal them. Findings spanning domains appear once when
either domain is enabled. Domain-neutral findings remain visible.

Rows expose rule, outcome, affected objects, evidence/message, and source where
available. Selecting a row shows its details and subjects. Highlighting involved
hardware is separate from following electrical continuity; provide explicit
Locate/Open actions that preserve the user's Domain set and explain hidden items.

For comparisons, use stable finding IDs per snapshot and distinguish new,
resolved, and changed results. Do not compute a verdict from a union of previous
failures and current results. Export the same scoped findings used by the table.

## 10. Implementation sequence and review checkpoints

Implement these as separate reviewable changes. Do not ship all visual and
semantic changes in one patch.

### A. Shared view state and Domain controls

Files: `app.js`, `model.js`, `schematic.js`, `loom.js`, `index.html`, viewer tests.

1. Add explicit view/domain state and the compatibility mappings above.
2. Replace the Lens select with two independent buttons, including the both-off
   state. Keep Domain selection stable during navigation.
3. Add the always-visible Connectivity/Assembly control. Route Connectivity to
   the existing schematic and Assembly to the existing Loom provider or the
   common unavailable state. Do not add harness overview rendering yet.
4. Move toolbar/legend state ownership to the shell. Add separate content hosts
   or lifecycle hooks for future table providers.
5. Preserve trace, selection, keyboard focus, and per-drawing viewport state.

Acceptance: both views can be selected in every scope; no silent fallback;
all four Domain states work; existing schematic traces remain correct.

Review checkpoint: inspect toolbar behavior, missing-data copy, mixed-domain
symbols, and navigation before proceeding with physical boundary drawings.

### B. Boundary read model and inspector interaction

Files: graph resolver/export integration, CLI embedding, new viewer boundary
model, `inspector.js`, Assembly provider, graph/CLI/browser tests.

1. Serialize snapshot-specific resolved access metadata with stable IDs.
2. Add boundary selection and contact-group inspection, including generic
   entries, multi-component terminal groups, spare/unexposed contacts, and mates.
3. Add equipment boundary points in the Assembly system interconnection provider.
4. Establish shared typed reference ownership for scoped reports and selection.
5. Verify Rust resolver and browser read model produce the same contact identity.

Acceptance: from the stand root, select CAB-1/X10 and trace from its table without
entering the cabinet; select the JB-1 entry and inspect X2 terminations; no duplicate
hardware/contacts or inferred mating relationship.

Review checkpoint: settle connector, entry, and leads interaction and appearance.
This is a deliberate checkpoint before harness bundle rendering.

### C. Harness bundles in parent Assembly

Files: dedicated physical projection/layout helpers, Assembly renderer, inspector
navigation actions, model and browser tests, new multi-ended example fixture.

1. Derive harness endpoints and constrained conductor membership.
2. Route two-ended and branched bundles orthogonally, with stable owner identity.
3. Implement body selection, drill-down, and exact member trace overlays.
4. Preserve generic unknown-access links, free ends, separate parallel harnesses,
   and comparison membership. Keep parent Connectivity unchanged.
5. Exclude authored lengths and proportions from the overview drawing.

Acceptance: the stand shows CAB-1 connected to JB-1 by W-FIELD-1; a branched
fixture splits by physical connectors; a traced contact highlights only its
known carried branches and survives cabinet/harness/parent navigation.

### D. Detailed Assembly consistency

Implemented: authored placement-only cabinet provider, shared component-face
rendering and bound-contact selection in detailed Assembly, domain-filtered Loom
and placement overlays, leaf Connectivity/Assembly navigation, snapshot-specific
layout membership, and explicit empty/partial/missing states. The
[`assembly-placements` proof](../examples/assembly-placements/README.md) records
the existing coordinate semantics and the deferred PCB import contract. No graph
schema, hardware records, or engineering rules changed.

Review artifacts: `out/viewer-placements.png` and `out/viewer-loom.png`, generated
by the browser acceptance suite. Real board geometry/import remains deferred as
specified below; BOM and Validation are the next separate increments.

Verification: all 68 viewer checks (36 model, 32 browser) and the Rust workspace
suite pass. Browser checks include all Domain masks, retained hardware positions,
contact identity across views, keyboard focus, partial/empty/missing layouts,
Loom overlays, and removed scopes using their previous contacts. Cabinet and
Loom screenshots were inspected; the existing golden graph is unchanged.

Review follow-up: the example now includes a partial nested module, a board with
component placements, and source-configured complete/removed-cabinet variants.
The linked README gives a click-by-click walkthrough and rebuild commands for
all review artifacts. Four focused browser scenarios pass against these examples.

Files: Loom/provider integration, Layout/representation validation only as needed,
cabinet and PCB fixtures, renderer tests.

1. Complete Loom integration with shared Domain and trace behavior.
2. Add a cabinet placement proof using recorded component placement and bound
   contacts; support partial and placement-only data.
3. Define the PCB provider contract and honest missing-layout behavior. Keep
   import/real copper rendering as a separately scoped future feature.
4. Exercise root, module, nested assembly, and leaf scopes through the same shell.

Acceptance: no detailed view silently changes representation or invents geometry;
selecting the same port in different representations follows the same graph ID.

### E. Scoped BOM

Implemented: `bom.js` reports each snapshot's real `Part` instances, rolled up
inclusively over the selected subtree and grouped by full part metadata under
the nearest owning assembly. Domain relevance is applied per instance before
grouping; unclassified material stays visible under every filter, including
both domains off. Lengths are reported as recorded, with no total for a group
holding any unmeasured member. The shell gained a BOM destination beside the two
drawings, a remembered last drawing, per-scope report sort/expansion/scroll state
held apart from the drawings' viewports, BOM row selection, constituent
inspection, an explicit Locate action, and CSV export of exactly the visible
rows. The [`bom-review` proof](../examples/bom-review/README.md) records the
counting rules and the deferred purchased-assembly policy. No graph schema,
hardware records, CLI output, or engineering rules changed.

Review artifact: `out/viewer-bom.png`, generated by the browser acceptance suite.

Verification: all 83 viewer checks (41 model, 42 browser) and the Rust workspace
suite pass. Model checks cover all four domain masks, inclusive nested and leaf
scopes, unclassified and shared parts counted once, full-metadata grouping,
unknown and partial lengths, stable identities under reordering, per-snapshot
membership and quantities, segment-only domain evidence, an assembly's own
recorded part, and that no read mutates the graph. A parity check runs `pf bom`
and `PFBom.snapshot()` over the BOM, harness, placements and branched-harness
graphs and asserts they count the same hardware, once per `Part` instance, with a
twelve-core cable counted as one length. Browser checks cover the active-view
states, hidden drawing controls, inclusive and leaf and empty scopes, domain
filtering against unchanged scope totals, a selected group hidden by a filter,
row selection that neither traces nor navigates, constituent inspection, Locate,
sort/expansion/scroll persistence across view switches, CSV content, comparison
deltas and Hide unchanged, a re-specified part moving between groups without
either group speaking for the other, live reload retaining report state and
reporting a group that is gone, and a stale drawing layout that cannot overwrite
the report. Light, dark and narrow renderings were inspected.

Files: shared/scoped reporting logic, new BOM model/table module, shell, inspector,
CLI export integration and parity tests.

Add the BOM destination only when scope aggregation, Domain filtering, empty
states, constituent inspection, and export are working. Include nested scope,
dual-domain quantities, mechanical materials, and baseline comparison.

### F. Scoped Validation

Implemented 2026-09-18. `validation.js` scopes each snapshot's authoritative
findings, exposes separate verdicts and diagnostics, and renders a sortable,
filterable table with matching JSON export. Hidden unresolved findings have an
explicit reveal action. A row opens shared inspector cards and never follows a
potential; Locate/Open resolve typed subjects in the relevant snapshot, including
previous hardware still present in the current design. Missing findings after a
rebuild are reported as gone, not silently replaced by another result.

`Finding` now carries typed subjects, exact affected-instance coverage and domains
while retaining legacy `at`. Generic producers resolve references by actual
records; harness route subjects include local section IDs and explicit scope.
A routable carrier without an authored harness layout reports insufficient route
membership. Placement-only cabinets remain outside harness analysis. The viewer
resolves older references through indexes without parsing IDs; absent references
remain visible at root without guessed child coverage. An all-not-applicable
set has its own verdict, and an empty set means no recorded coverage.

Watch publishes `build-status.json` separately from the last good design. The
viewer checks publication revisions around graph fetches, shows building/failed
or unknown freshness, preserves report state and recovers on successful rebuild.
Source/graph diagnostics and engineering outcomes remain separate.

The [review example](../examples/validation-review/README.md) demonstrates a
cross-cabinet mismatch, its repair, its removal, unrelated hardware with no
coverage and an all-not-applicable scope. The default, fixed and removed exports
are under `out/validation-review*`; browser screenshots include light, dark,
narrow and failed-build states.

Verification: 133 Rust tests, 45 model checks and 47 Chromium checks pass;
formatting and Clippy with warnings denied pass. The golden graph delta only
adds structured metadata to the existing generic finding. No topology changed.

Original deliverable:

Files: finding subject/coverage metadata, shared ownership/domain indexes, new
Validation model/table module, shell, watch/error integration and tests.

Add the Validation destination with the full-scope verdict, filtered findings,
coverage states, cross-boundary relevance, current/previous comparison, and stale
build reporting. Share presentation with the inspector's existing finding cards.

### G. Migration cleanup and documentation

Implemented 2026-09-18. The shell uses a report-provider registry and per-scope,
per-report state so BOM and Validation cannot overwrite each other's controls or
scroll positions. Both share drawing lifecycle invalidation and the remembered
last drawing. Inspector cards use the same findings/verdict presentation as
Validation; old `findingOwner`, `projectLens` and `defaultLens` helpers and their
callers are removed. Serialized `View(lens=)` and symbol-view keys remain
supported as compatibility metadata.

Help and current authoring/viewer references describe the four destinations,
Domain behavior, finding selection, coverage and live freshness. The capture
script retains its component galleries and adds every destination at every module
scope, in both themes, including empty and unavailable states. `PF_BROWSER`
selects Chromium; inventory entries include view/scope/theme/provider, and
rendering errors fail the command. The review example generated 32 such captures
with no rendering errors. Product review remains separate from these checks.

Original deliverable:

Update the authoring/viewer plans, legends, help, screenshot tooling, and exported
HTML assets. Remove obsolete UI Lens/overview controls and legacy-only internal
aliases after callers and tests are migrated; continue reading old graph metadata.
Update old roadmap status rather than leaving contradictory view taxonomies.

## 11. Verification strategy

### Model and graph tests

- All four Domain masks over electrical-only, fluidic-only, mixed, and neutral
  objects; no graph mutation from filtering.
- Logical IO grouping differs from physical connector grouping on the same
  fixture; two interfaces on one connector and one interface split across two.
- Original port identity through cabinet/PCB re-export, grouped terminal contacts,
  generic entry IDs, unassigned contacts, and same-net ambiguity.
- Stable presentation IDs under filtering, reordered records, and live rebuild.
- Harness membership with branches, splices, free ends, same-cabinet returns,
  parallel harnesses, and common potentials shared outside the harness subtree.
- Current/previous exposures, removed contacts, and changed pin assignments.
- Inclusive scoped BOM counts, neutral material, shared components counted once,
  partially specified lengths, and report/export parity.
- Cross-scope/multi-domain findings deduplicated, all-not-applicable coverage,
  hidden failures, missing data, invalid graph input, and stale build results.

### Browser acceptance

Use the existing Playwright harness and generated offline HTML:

1. Switch Connectivity/Assembly at root, cabinet, harness, board fixture, module,
   and component scope. Missing data never disables the control.
2. Toggle domains independently, including both off. Navigate with a hidden
   selection/trace and restore it by re-enabling its domain.
3. Inspect a connector at system level; follow a table row; switch views; open
   the harness; navigate back. Verify the same potential throughout.
4. Double-click a harness without broadening the trace on the first click.
5. Switch between drawing and reports; retain inspector identity and restore
   each view's scroll/viewport. Check keyboard and touch-equivalent actions.
6. Compare previous/current designs and apply Hide unchanged independently of
   Domain filters. Verify correct old contact identities and report counts.
7. Rebuild with added/removed hardware, missing layout, and an evaluation error;
   ensure stale async layouts cannot overwrite the new view.
8. Test light/dark themes, narrow viewports, offline file loading, and unavailable
   local storage. Domain toggles and active view are readable without colour.

### Commands and artifacts

Run proportionate checks after each increment:

```sh
cargo test --workspace --locked --offline --manifest-path pathfinder/Cargo.toml
node --test pathfinder/viewer/model.test.mjs
cd pathfinder/viewer
npm test
```

Browser checks require the repository's Playwright dependency and browser setup.
Build the stand, configurable stand, and dedicated boundary/branched fixtures
through the normal CLI to verify JSON and embedded HTML together. Update
`visual-review.mjs` from legacy lens selectors to view/domain controls and capture
the specific scope/view/filter combinations under review.

Review screenshots for endpoint labels, branch readability, trace overlays,
missing-data states, and filtered-report summaries. Any golden graph update must
be reviewed separately from screenshot changes; a presentation refactor should
not silently alter hardware or electrical continuity.

## 12. Decisions to confirm at the relevant checkpoint

These are proposed defaults, not blockers for preparing the implementation:

1. Allow both domains off, retaining neutral physical context as specified.
2. Start new documents with both domains enabled; honor explicit legacy defaults
   only at initialization, not on every navigation.
3. Retain hardware silhouettes in Assembly while filtering connection overlays.
4. Use authored wire colours consistently when Electrical is enabled, including
   the combined Connectivity display.
5. Use inclusive subtree BOM by default and retain neutral material under Domain
   filters; show full-scope totals alongside filtered rows.
6. Keep the full-scope Validation verdict visible regardless of table filters.

The key constraint is consistency of meaning: changing view changes the question,
changing scope changes the object under study, and Domain toggles change which
connection domains are visible. None of those actions changes the underlying
design or silently replaces the user's followed trace.
