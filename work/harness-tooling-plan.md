# Harness tooling plan

Audit 2026-09-14: milestones 1 and 3 and the vector/specification portion of 2
are implemented. The sourced connector family and asset pipeline remain open.
Milestone 4 is partially implemented: scoped BOM shipped in `adddf8a`; cut and
termination tables remain. Scoped Validation shipped in the 2026-09-18 R1/R2
implementation; see the [decision inventory](README.md). Milestone 5 already has mating,
wire-size/insulation and route checks, but needs fuller installation records,
real catalogue data and length policy. The [views plan](viewer-views-implementation-plan.md)
supersedes the old Schematic/Loom/Lens controls described below. See the
[decision inventory](README.md); the original foundation and milestone narrative
below records earlier states, not a current missing-feature checklist.

Created: 2026-09-08. Status: milestones 1–3 implemented; later milestones proposed.

Quick sprint: Electrical now renders solid and ordered striped conductor colours,
with neutral fallbacks and colour-preserving trace/comparison outlines. A connection
with no authored conductor is a thin dashed hairline with no casing, named in the
legend and the inspector, so stating continuity never looks like drawing a wire.
Colour codes are now checked where they are authored, and `din47100` is a first
named scheme with a cited source, kept separate from the fixture palette it
replaces. Both themes and System overview behavior are covered by browser
checks. Preview: `out/harnessing/index.html`; visual checks:
`out/viewer-wire-colours-{light,dark}.png`. Milestone 1 is complete.

Milestone 2 is complete except for assets. Typed representation descriptors,
contact-bound pin regions, and an inspector preview are checked at both the
source and the saved graph; the mating and wire-entry faces of one connector
select the same contact as its schematic pin. Mating interface and contact
specification records are authored, validated, and reviewed by a check engine
that reports pass, fail, insufficient information, or not applicable, and a
design with anything unresolved is never reported as validated. Deferred by
choice: photo and 3D assets with their bundling and comparison behavior, and a
sourced connector family — `demo-4` in `libraries/hardware/connectors.star` is
an invented demonstration and says so.

Milestone 3 is complete. An assembly carries an authored `Layout`: placements
in drawing coordinates, breakout points, and route sections with their own
dimensions and their cable membership. The viewer offers Schematic and Loom as
two drawings of one design — a pin followed in either is the same pin in the
other — and a run of harness is drawn as an envelope rather than as a wire or a
hairline. Route membership, continuity, and length are three checks in the same
engine, so a breakout that divides a conductor fails and a cut shorter than its
route fails, while an unmeasured section and unrouted hardware are reported as
unrecorded. `pathfinder/viewer/` is now `model.js`, `ui.js`, `schematic.js`,
`loom.js`, `inspector.js`, and a shell. Deferred by choice: interactive drag
editing with source writeback, and the BOM and Connections assembly views,
which are milestone 4.

The next product focus is an interactive harness document for experimentation,
assembly understanding, and fault tracing. This plan follows the shared component
library work and refines the priorities in [WireViz coverage](wireviz-coverage.md).
It is the proposed sequence for the harness pilot in the
[viewer experience plan](viewer-experience-plan.md). Review each working milestone
before expanding to the next; do not implement the whole roadmap in one pass.

## Current foundation and actual gaps

- `std/components.star` has callable component types with fixed pins and declared
  attributes. Common datasheet metadata exists. Lists/dictionaries have no nested
  field schema, so they are insufficient by themselves for validated attachments
  or connector specifications.
- `std/harness.star` describes cable cores, pairs, screens, drains, and cut length.
  Segment attributes already carry colours and gauges. `std/colours.star` is a
  small repeating fixture palette despite its IEC-sounding helper name; it must
  not be represented as complete standards coverage.
- The viewer has three domain lenses, shared selection/tracing, and schematic
  vector symbols with bound connection anchors. It paints electrical paths with
  domain/selection colours. Symbol anchors are border connection points, not
  arbitrary clickable physical pin regions.
- The graph knows electrical continuity, not loom routing, breakout positions,
  installation geometry, or terminal/contact installation records.
- The CLI exports connections, BOM counts/material totals, and a cut list.
  These are not yet integrated as assembly views in the offline viewer.
- Evaluation checks face gender/count and pin allocation; graph validation checks
  references, domains, and allocation consistency. These are not mechanical
  mating or wire/contact compatibility checks. Existing saved-JSON validation
  does not enforce every rule applied during source evaluation.

## Proposed decisions

### Wire colours belong to physical conductors

In the Electrical lens, paint an identified physical conductor using its declared
colour. Keep the current electrical/fluidic colours in System overview. Use
neutral theme-aware grey for unspecified physical colour, identified as
"Colour unspecified" in details. A conductor keeps its casing whether or not its
colour is known, because a casing means a wire exists. A logical net connection
without an authored conductor drops the casing entirely for a thin dashed neutral
hairline, named "No conductor authored" in the legend and details: most cabinet
internals are such connections, so this fallback has to stay quiet enough that
real conductors remain the loudest thing in the drawing. Neither fallback is an
inferred material specification.

Colour belongs to a conductor segment, never to its entire net or traced
potential. A trace can pass through a red wire, a terminal, and a black wire.
Retain those colours and emphasize the followed path with an outline/weight and
subdued surroundings. Change comparisons also need a separate outline/pattern
channel so change state does not replace physical colour.

Support solid colours and ordered base/stripe colours. White and black need a
contrasting casing in both themes. Keep physical colour codes in details; do not
relabel a shade because a display cannot reproduce insulation precisely. Unknown
legacy strings remain visible with a diagnostic/fallback, not a silently guessed
colour. New structured definitions reject invalid codes.

A folded multi-core cable is an aggregate: use a neutral bundle appearance and
expose individual coloured conductors on expansion/trace. Do not paint it as the
first core, confuse jacket colour with core colour, or average its colours.
Only propagate colour onto a drawn termination stub when it is unambiguously
associated with one physical conductor. Net fan-outs alone cannot establish that.

Separate two library responsibilities: colour codes and renderable swatches;
named core/pair assignment schemes. Add explicitly identified, source-checked
schemes incrementally. Retain a compatibility alias for the fixture palette
without presenting it as a verified IEC scheme. Manufacturer cable construction
takes precedence over a generic scheme; a scheme does not define connector pinout.

Done: `@pf/colours.star` holds the code table, the `colour(code)` check every
new definition passes through, `din47100(n)` transcribed from a cited source,
and `fixture_core_colours` with `iec_pair_colours` kept as an alias. A generic
cable that consulted a scheme records `colour_scheme` so the inspector can say
where its colours came from; a stated construction credits nothing.
`examples/harnessing/scheme-cable.star` shows twelve cores including the
scheme's first two striped rows.

### Component representations are structured attachments

Keep common optional fields on ComponentType: datasheet and a collection of
representations. Introduce validated representation descriptors rather than
loosening instance attributes into arbitrary dictionaries. Component-specific
fields remain declared by their type. Definition assets belong beside shared
hardware; placement and routing belong to the assembly.

Each representation needs a stable ID, kind, label, asset reference, coordinate
system, orientation/view-side information, and optional pin-region bindings.
Kinds can include schematic, mating face, wire-entry face, footprint, photo, and
3D model. A component can have several representations of the same kind.
Supported roles should be extensible without implementing every file format now.

Done: `representation()` carries ID, kind, label, declared units, size, drawn
geometry, landmarks, contact-bound regions, and a source note; `ComponentType`
attaches a list of them. Kinds are schematic, mating face, wire entry, and
footprint — all inline vector geometry, so the exported viewer needs no
external file. Photo and 3D kinds are the next entries in that set rather than
a different mechanism.

For the first physical view, use constrained 2D vector geometry with explicit
pin hit regions. Reuse the existing vector/port-binding concepts, while keeping
schematic anchors and physical hit regions distinct. Support local PNG/JPEG
photos with optional separately authored overlays. A plain photo remains useful
without pretending to know its pins. Broad SVG/DXF/KiCad import is a later adapter
task; arbitrary external CAD files do not acquire pin awareness automatically.

Bind regions to stable physical ports, never signal/net names. Multiple regions
may refer to one port; a component need not expose every port in each view.
Validate unknown targets, duplicate region IDs, geometry, declared units, and
asset resolution. Explicitly record mating face versus wire-entry face and
orientation landmarks. Mirroring artwork never silently changes pin identity.

Done: regions bind by contact name, and every rule above except asset
resolution is enforced by both the evaluator and saved-graph validation.
`connector_faces()` mirrors one grid into a mating face and a wire-entry face,
which is exactly why the binding cannot be positional.
Complex devices can later expose named connector groups through qualified ports
or child instances using the existing physical hierarchy.

Done: the inspector preview sits above the details, is vertically resizable,
starts at roughly half the viewport height, and lists its view choices above
the drawing. Clicking a contact region selects the same port as its schematic
pin, and a followed potential highlights the regions on it.

Put a resizable component preview at the top of the inspector, roughly half its
height when useful, with representation choices above it and details below.
Use concrete labels such as "Mating face", "Wire entry", and "Photo"; offer a 3D
choice only when rendering is supported and an asset exists. Clicking a pin
region follows the same potential as clicking its schematic pin or table row.
Selecting in another view highlights the corresponding pin regions.

Bundle supported assets for offline use, resolve them relative to their defining
library, and include them in rebuild/watch and comparison behavior. Keep source,
revision, and redistribution information with assets. Asset changes must not
silently alter an old exported document. Missing/unsupported art gets a useful
fallback. No 3D engine or general CAD editor in the initial scope.

### Assembly representation is separate from connection domain

Introduce assembly-level choices such as Schematic, Loom, BOM, and Connections.
The existing Electrical / Fluidic / System overview selector remains relevant
to schematic projection; it is not another name for physical layout. Show only
representations that make sense for the selected assembly.

All views share instance, port, conductor, selection, and trace identities.
Switching views preserves selection and scope. Do not generate a second set of
electrical objects just to draw a loom.

The loom needs a separate physical route graph: connector exits, breakout points,
route sections, and membership of cable/wire instances in each section. Bind
conductor endpoints to physical terminations and route membership to the existing
conductors. A loom split is not an electrical splice. A screen bond is electrical
continuity and is not a mechanical branch. Crossings without a declared join
remain crossings.

Start with an authored 2D flattened layout in a focused assembly layout file:
component placement/orientation, branch points, and explicit route sections.
Source remains authoritative; interactive drag editing and its source-writeback
design come later. Without a layout, keep the schematic available and explain
that a physical layout has not been authored. An automatic diagram must not look
like verified manufacturing geometry.

Keep schematic display coordinates separate from measured dimensions. Explicit
route dimensions may be in mm even when the drawing is not to scale. Cable cut
length, routed length, and termination/service-loop allowances are different
quantities. Initially preserve authored cut lengths and show authored route
dimensions separately. Do not derive cuts from screen pixels or overwrite a cut
with a route sum. Later, a declared length policy can choose the authoritative
input and validate or derive the others with tolerances.

Draw bundle envelopes and breakouts, with selected conductors exposed through
their actual route in their physical colours. Show pairs and screen membership
on inspection without filling the full loom with twisted line art. Display cable
IDs and explicit length labels; connector face insets remain available through
the inspector. Show declared free/spare ends rather than omitting them.

Done: `Layout()` attaches placements, branch points, and route sections to an
assembly, authored with `place`, `branch`, and `section` from
`@pf/routing.star`. `PF.loom()` projects it onto the instances, ports, and
conductors the schematic already uses. A run of harness is an envelope, a
breakout a dashed ring, and a conductor appears inside a run only while it is
being followed — in its own colour, through the sections it actually takes.
Placement coordinates are drawing coordinates and no length is read out of
them; `route-membership`, `route-continuity`, and `route-length` say what the
records do and do not settle, and `pf cutlist` reports the cut and the route as
two quantities. `examples/harnessing/split-harness.star` is the branched
demonstration. Interactive editing and its source writeback remain ahead.

#### What milestone 2 leaves in place for this

Reuse rather than reinvent:

- **Findings, not a new reporting path.** `Design::review()` in
  `pf-graph/src/review.rs` runs inside `derive_nodes`, so saved and
  source-built designs are judged identically. Route membership, continuity,
  and length checks are new checks in that engine. They report pass, fail,
  insufficient information, or not applicable; a missing route dimension is
  insufficient, never a fail and never a silent pass. `Finding.at` carries
  selectable IDs and the inspector already renders them as links.
- **`Quantity` and declared units.** Route dimensions use the existing
  `{value, unit}` record and are never converted. Representations already
  prove the pattern: `units` is required and an unsupported one is refused
  rather than assumed. This is also how cut length, routed length, and
  allowances stay separate quantities rather than one number.
- **A drawn view is not a placement.** `representation()` is definition
  geometry attached to a `ComponentType`; where an instance sits in a loom is
  assembly data and belongs in the new layout record, not in a representation.
  The two meet only through the existing stable port and contact identities.
- **Weight already carries meaning in the Electrical lens.** A cased line is a
  conductor; a hairline with no casing is continuity nobody authored a wire
  for. A route section is neither, so it needs a third appearance rather than
  a borrowed one — the same reason a loom split must not look like a splice.

Deferred by choice in milestone 2, so do not build on them: photo and 3D
assets with their bundling and comparison behaviour, and a sourced connector
family. `demo-4` in `libraries/hardware/connectors.star` is invented and says
so; connector face insets in the loom can use it, but nothing in the route
model should assume real cavity geometry.

Two practical notes. `pathfinder/tests/fixtures/stand-1.json` is a golden graph:
regenerate it whenever the design shape changes, after reviewing the delta
record by record. And `pathfinder/viewer/app.js` is now carrying the canvas,
the inspector, the physical-view preview, and the findings list; the loom is
the point to split projection and rendering into their own modules, as the
delivery notes below already require.

### Validation requires explicit physical relationships

Use small typed specification blocks attached to component types, and explicit
relationships authored in assemblies. Do not infer mechanical compatibility from
names, equal pin counts, or a single male/female flag.

| Record | What it describes |
| --- | --- |
| Mating interface | Family/interface ID, housing role, shell size, key/polarization variant, cavity layout, explicit compatible interfaces and contact correspondence |
| Contact specification | Compatible housing cavities, contact role, supported wire sizes, insulation diameter, conductor construction and termination method |
| Installation/termination | Which contact occupies which cavity; which wire end is terminated there; splice membership, accessories and any permitted multiple-wire termination |
| Cable/wire construction | Conductor gauge, insulation diameter, core/pair/screen membership, ratings and bend constraints when supplied |
| Route and length policy | Physical membership, section dimensions, end allowances and tolerances |

Keep separately purchased housings, contacts, seals, and backshells as BOM
instances, composed into reusable connector assemblies. Installed contact and
wire associations reference those instances rather than counting them again.
An integrated connector can remain one physical component with internal contact
specifications. Cavity designation and contact electrical identity need an
explicit mapping; equal numbers on two mating products are not a universal rule.

Done: `MatingInterface` and `ContactSpec` in `@pf/specs.star`, reviewed by
`Design::review()` alongside `derive_nodes` so saved and source-built designs
are judged identically. Findings carry pass/fail/insufficient/not-applicable,
name the parts, contacts, and conductors they are about, and are selectable in
the inspector. `pf check` refuses to call a design validated while anything is
insufficient; `pf findings` prints them as JSON. Installation records beyond
`terminations`, separately purchased contacts, and route/length policy remain.

Start validation alongside each new model, then expand with real catalogue data:

- Valid representation bindings and view orientation metadata; consistent
  definition variants and actual physical pin identities.
- Compatible mating interfaces and complete intended contact correspondence.
- Correct contact in cavity; wire size and insulation diameter permitted by that
  contact; no double occupancy or multiple wires unless explicitly supported.
- Required terminations present; spare/unused ends explicitly declared; every
  intended physical connection accounted for rather than left as a logical fan-out.
- Pair/screen membership and declared screen termination policy; no universal
  assumption that a shield must be earthed at just one end.
- Route membership and continuity, then lengths/allowances and minimum bend
  constraints when the required physical dimensions exist.
- Later: ratings against authored operating conditions, bundle fill and thermal
  constraints, tooling/strip/crimp instructions, and assembly test requirements.

Each check reports pass, fail, or insufficient information (plus not applicable
where appropriate). Missing specifications cannot produce an overall green
"validated" result. Separate incomplete experimental designs from an explicitly
requested release profile; incomplete data should not prevent exploration.
Diagnostics reference relevant parts, pins, and supplied limits and are selectable
in the viewer. Run the same engineering rules on canonical saved designs and
source-built designs, distinct from format/reference validation.

Gauge conversion stays out of the first UI milestones. Preserve authored units
in drawings and records. Normalizing units may become useful when comparing a
wire against a contact specified in another unit, but numerical area equivalence
does not prove that a commercial wire size or construction is approved for a
contact. Keep manufacturer accepted sizes/limits and report unknown compatibility
when cross-unit evidence is insufficient. An optional secondary display unit can
be added later without rewriting the physical definition.

### The workbench goes beyond a BOM

Integrate the existing BOM, cut list, and connection records as assembly-scoped
views. A BOM answers which parts and how many; fault tracing needs a termination
table: component/cavity/contact, conductor identity, colour, gauge, opposite end,
and relevant validation findings. Group repeated component information as in the
current inspector. Row selection highlights the same hardware in every view.

Keep future assembly instructions and test procedures as layers referencing the
same stable identities. Measurement results must reference a design revision,
physical unit/run, fixture mapping, expected result and observed result. A failed
measurement must not rewrite intended connectivity. Begin later with expected
continuity/isolation checks for a defined passive harness scope; connected active
devices and general component behavior need explicit test models. Live instrument
control and an instruction-authoring engine are deferred.

## Delivery sequence and review criteria

| Milestone | Deliverable | Acceptance exercise |
| --- | --- | --- |
| 1. Read real wire colours ✓ | Shared code/stripe handling, Electrical rendering, clear fallback, trace/diff styling; initial verified scheme helpers | Trace the red wires and black loop in POWER-BREAKOUT and both ordered stripe colours in DATA-LINK, light/dark themes; System overview keeps domain colours |
| 2. Inspect a physical connector ✓ | Typed representation descriptors, offline assets, inspector preview and port hit regions; initial connector/contact specification and binding checks | Use one documented connector family, select the same pin in mating-face and wire-entry views, trace it in the schematic; demonstrate an invalid binding and missing specification |
| 3. Explore a physical loom ✓ | Assembly representation switch, explicit route/layout model, connector placement, breakouts, route-aware coloured tracing and dimensions | Follow one pin through a split harness, preserve selection when switching views, distinguish a mechanical split from a splice, show cut and route lengths correctly |
| 4. Use the harness at the bench | Integrated BOM/cuts/termination tables and selectable validation findings | Find an endpoint from its physical connector marking, follow its opposite end, locate required contact and material, and identify an unresolved termination |
| 5. Catch assembly mistakes | Mating/contact/wire compatibility rules, completeness reporting and length policy using sourced component data | Reject a wrong key, wrong contact, unsuitable wire/insulation, and unsupported double termination; report missing data honestly |

Milestones 2–4 include reference/integrity checks for their own data. Milestone 5
expands engineering compatibility rather than postponing all validation until
after the UI. The first valuable review is milestone 1; the first representative
physical prototype is one connector family plus a small branched harness.

Keep reusable types, assets, and specifications under `libraries/hardware/`;
generic colour/representation/routing helpers under `pathfinder/std/`; canonical
records and validation in `pf-graph` with source construction in `pf-eval`.
Add dedicated viewer projection/rendering modules instead of putting every new
representation into `app.js`. Keep layout files and demonstrations under
`examples/harnessing/`; the process stand is a compatibility check.

Validation per milestone: meaningful model checks, source/saved-design parity
where relevant, focused browser interactions, and visual review in both themes.
Retain offline loading, live refresh, old-design fallbacks, comparison snapshots,
stable identities, and unchanged electrical connectivity when only artwork or
placement changes.

## Reference checks

- [WireViz syntax](https://github.com/wireviz/WireViz/blob/master/docs/syntax.md)
  distinguishes explicit wire colours from generated colour-code sequences.
  Use that separation, with manufacturer-specific construction preserved.
- [KiCad PCB editor documentation](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html)
  associates footprint pads and schematic pins by their numbers. This supports
  keeping physical port identity separate from representation geometry; it does
  not imply Pathfinder already imports KiCad footprints.
- [Molex 39-00-0047](https://www.molex.com/en-us/products/part-detail/39000047)
  specifies accepted AWG sizes and a separate insulation diameter range. This is
  a concrete reason that gauge-only validation is insufficient, not a connector
  selection for the example. Choose the complete family and reviewed drawings
  together during milestone 2.
