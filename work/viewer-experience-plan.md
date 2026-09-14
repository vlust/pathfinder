# Pathfinder viewer experience plan

Audit 2026-09-14: steps 1–6 and the component correction pass are implemented;
missing feedback records do not mean missing implementation. The later
[views plan](viewer-views-implementation-plan.md) supersedes the Lens taxonomy
and parts of steps 7–8. Inspector/tracing polish and specialized notation remain
candidates, not an instruction to restart the old sequence. See the
[decision inventory](README.md). Status and feedback entries below are historical.

Created: 2026-09-06. Status: step 1 accepted; steps 2 to 6 implemented,
awaiting feedback.

This is the working plan for improving design exploration after v0. It records
the user's direction and feedback checkpoints so work can continue across
sessions. The [completed v0 plan](archive/plan.md) remains a historical record;
the [implementation reference](../pathfinder/README.md) describes current behavior.

## Intent and agreed direction

Make the viewer comfortable to look at for long periods, and make it easy to
answer: What am I looking at? Where does it belong? What does it do? What
connects here?

- Flat styling: warm white with black lines, or soft dark grey with white
  lines. No gradients, decorative glow, or excessive rounded corners.
  The visual reference is a cream terminal with crisp dark text, thin borders,
  and sparse teal, green, and amber accents. The terminal itself need not be
  reproduced. Exact colors and typography remain open for feedback.
- Minimal information on the canvas, with explicit meaning for each label,
  symbol, count, and connection. More detail should be easy to discover.
- Clear containment in the navigation tree and clear physical identity for
  components and assemblies. A tag such as `X1` is insufficient by itself.
- Source-authored documentation is a core exploration feature. Provide native
  docstrings for modules and a natural place to document components, harnesses,
  cabinets, boards, and other design objects in code, then display that prose
  in the viewer.
- An extensible symbol library should let authors attach representations to
  components. A component can have different symbols for different views.
  Presentation should support the design process without requiring every
  component to fit a predefined visual category.
- Introduce drawing lenses early: users should know whether they are viewing
  a harness, cabinet, PCB schematic, fluidic system, or overall system, even
  while some lenses initially share the same renderer.
- Electrical and fluidic are connection domains. Harness, cabinet, and PCB
  describe different contexts within the electrical domain. Keep these
  concepts distinct when designing the controls and metadata.

## How to work through this plan

Implement one numbered step at a time. Show a working preview against the
same example design, summarize validation, and collect guided feedback before
starting the next step. The user requested these checkpoints; they are part
of the workflow. Do not implement the entire roadmap in one pass.

Each step should leave a usable viewer. Record changed files, preview commands
or artifact paths, checks run, feedback, and unresolved choices here. Mark a
step implemented separately from feedback accepted. Later steps are proposals
that can be revised as earlier previews teach us what works.

Current next action: review the step 6a visual corrections in the rebuilt
previews and component gallery, especially the harness, cable, connector, and
tank drawings. Check `FV-201` and `VV-202` across the three domain views too. The user asked
for independent electrical/fluidic symbols grouped by one physical identity box.
Step 6 is implemented; visual feedback is pending. Earlier unaccepted steps
remain open for feedback; step 7 has not started.

## Observations at the start of this plan

Inspected on 2026-09-06, before step 1. Steps 2 to 4 have since addressed the
tree, badges, inspector, identity, and instance documentation:

- The tree uses small indentation and bold assembly names; its expanded state
  is reconstructed during rendering from the viewed and selected paths.
- Canvas subtitles generally show `module`, `component`, or assembly kind.
  Useful physical types already exist in some `Part(kind=...)` metadata.
- Corner badges count highlighted descendant ports, without visible wording
  explaining the count.
- The inspector displays a raw JSON record prominently, while tracing controls
  and the electrical/fluidic/change legend are always visible.
- All contexts use one box-and-connection projection. Cables and tubes can be
  folded into edges. There is no component symbol library or dedicated
  instance documentation field in the current graph model.
- Connector modules illustrate the identity gap: `X1` in the field harness
  contains a connector component with useful part metadata, but the wrapper
  itself appears as a generic module. Names must not be used to guess type.

## Steps and feedback checkpoints

### 1. Establish the visual foundation

Status: implemented and accepted, including JetBrains Mono.

Implemented in `pathfinder/viewer/index.html` and `pathfinder/viewer/app.js`:

- Warm light (default) and soft charcoal palettes, with an Appearance selector
  in the header. Preference persists when storage is available; switching also
  works when storage is disabled.
- Shared color tokens; JetBrains Mono throughout the interface, including
  headings, identifiers, drawing labels, and prose; flat canvas and surfaces;
  square drawing boxes and count badges; small control corners; no dotted
  gradient or highlight glow.
- Teal electrical and amber fluidic connections. Neutral selected-box fill and
  thicker highlighted connections retain domain/comparison colors. (Superseded
  in 5a: a followed potential now takes its own colour, and only a comparison
  falls back to weight.) Drawing
  strokes remain visible when zooming out. Change legend is comparison-only.
- Theme-aware focus outlines and form controls. Panels fit the available desktop
  height and retain the existing stacked layout on narrow screens.

Typography revision: the user liked the initial styling and requested JetBrains
Mono. The font stack prefers JetBrains Mono and recognizes the locally installed
JetBrainsMono Nerd Font variant. This trial uses system fonts without network
requests or embedded font assets; other machines use the monospace fallback if
neither variant is installed. Font sizes are unchanged for this comparison.
Chromium confirmed the actual rendered font is `JetBrainsMono NF` in headings,
summary text, and canvas titles. Both previews and screenshots were rebuilt;
browser spot checks passed, including the narrow viewport.

Preview: [stand viewer](../out/stand-1/index.html), with a
[two-probe comparison](../out/stand-1-two/index.html). These are generated,
ignored artifacts; rebuild with the commands below if absent. Screenshots are
in `out/viewer-{light,dark}-{overview,harness,comparison}.png`, with an additional
`out/viewer-narrow.png`. The harness screenshots show a selected connector.

Validation: CLI build; JavaScript syntax and graph-operation checks; all three
existing Chromium acceptance tests (navigation/trace, comparison, live refresh);
browser spot checks for switching/persistence, disabled storage, conditional
legend, selection, active comparison trace, visible focus, and a 720px viewport.
Text and semantic palette colors have at least 4.5:1 contrast against the canvas
in both themes. Screenshots reviewed for both palettes, overview, harness,
and active comparison. Full-sheet Fit still makes labels small on large graphs;
this existing layout/zoom limitation remains for later exploration work.

The following scope and feedback criteria remain the basis for review:

Deliver two switchable palettes on the existing viewer: warm white/near-black
and soft charcoal/off-white. Start with the light palette as the proposed
default. Use shared style tokens, flat surfaces, thin borders, mostly square
corners, and consistent text hierarchy. Explore monospace for identifiers and
headings without committing to monospace for all prose.

Use color for declared purposes. Keep electrical and fluidic accents consistent;
give selection a clear treatment distinguishable from domain and change state.
Show comparison colors and their legend only during comparison. Preserve
visible keyboard focus and readable labels in both palettes.

Validate with the generated stand viewer, including a selected object, a
highlighted connection, and a comparison. This step changes presentation;
navigation and connectivity semantics remain as currently implemented.

Feedback: Which palette is comfortable for sustained use? Is contrast too
sharp or too weak? Is text readable at the preferred density? Are accents useful?

### 2. Make containment and navigation obvious

Status: implemented; feedback pending.

Implemented in `pathfinder/viewer/index.html` and `pathfinder/viewer/app.js`;
browser coverage updated in `pathfinder/viewer/app.test.mjs`.

- Wider tree pane, visible branch guides, aligned chevrons and leaf spacing,
  compact full-row selection, and an independently scrolling tree.
- Chevron expands/collapses without navigating or selecting. Clicking a name
  selects the object in its containing drawing. A separate **→** control opens
  a module drawing. Canvas clicks still select, double-clicks open modules,
  and the inspector's Open module action remains available.
- Explicit **Viewing** marker and stronger current breadcrumb distinguish the
  open drawing from the selected object. Selecting a port/net marks its owner
  in the tree. **Locate** reveals a selection after branches are collapsed.
- Expanded/collapsed branches survive selection, navigation, filtering, and
  live refresh in the same open viewer. Deleted paths are pruned; expansion
  state is not persisted across page reloads. Tree scroll position and keyboard
  focus survive rerendering; selecting an object reveals its ancestors.
- Search results show a short name plus parent context and reveal the matching
  row without opening the selected module. Full identifiers remain in tooltips.
  Searching for an object hidden by Hide unchanged clears that filter so the
  result can be located.

Preview: [stand viewer](../out/stand-1/index.html) and
[comparison viewer](../out/stand-1-two/index.html), rebuilt for this step.
Screenshots: `out/viewer-tree-light.png`, `out/viewer-tree-dark.png`, and
`out/viewer-tree-search.png` (generated, ignored artifacts).

Validation: CLI build and both example artifacts; JavaScript syntax and
graph-operation checks; all five Chromium acceptance tests. New coverage checks
separate selection/expansion/opening, keyboard focus and Tab/Enter/Space controls,
preserved unrelated expansion, deliberately collapsed branches across live
updates, contextual search/reveal, Locate, filtered search, and a 720px viewport.
Existing tracing, offline use, comparison snapshots, and live refresh checks pass.
Both palettes and the search preview were visually reviewed.

Feedback exercise: expand `W-FIELD-1`, select `X1`, then use **→** to enter its
drawing. Visit `CAB-1` and return; try searching for `X1` to distinguish the
harness connector from the junction-box connector. Does the distinction between
expanding, selecting, and opening feel natural? Is containment clear enough?

Original scope and review criteria:

Add branch guides, useful indentation, aligned expansion controls, and full-row
selection. Preserve expanded branches across selection and live updates where
the objects still exist. Distinguish the viewed assembly from the selected
object. Separate branch expansion from entering a drawing, and make the
selection/open interaction consistent between tree and canvas.

Keep the breadcrumb clear. Search results should show parent context and reveal
the matching object in the tree. Avoid requiring full instance paths in every
row. Retain keyboard access to expansion, selection, and opening.

Validate by finding a connector in `W-FIELD-1`, opening its parent, navigating
to `CAB-1`, and returning without losing orientation or unnecessarily collapsing
branches. Check navigation after a live update.

Feedback: Is it immediately clear what belongs to what? Are selection and
opening predictable? Does the tree show enough context without becoming noisy?

### 3. Introduce object identity and drawing lenses

Status: implemented; feedback pending.

Implemented in `pathfinder/crates/pf-eval/src/modules.rs`, the viewer
(`index.html`, `app.js`, `model.js`), and the example sources; coverage in
`pathfinder/crates/pf-eval/tests/modules.rs`, `viewer/model.test.mjs`, and
`viewer/app.test.mjs`.

- New `View(kind=, purpose=, lens=)` declaration attaches presentation metadata
  to the current instance under `properties.viewer`. It creates no hardware,
  rejects empty values, unknown lenses, duplicate declarations, and use at
  `load()` time. `Connector.star` and `probe.star` declare their own identity,
  so a wrapper module states what it is instead of inheriting a child's type.
- `PF.identity` resolves a physical type from authored `View(kind=)`, then
  `Part(kind=)`, then assembly kind, and falls back to the honest `Module` or
  `Component`. Boxes show name, type, and an authored purpose when present;
  the full path, type, and purpose remain in the box tooltip.
- A Lens control offers System overview, Electrical, Fluidic system, Harness,
  Cabinet, and PCB. Defaults come from `View(lens=)`, then assembly kind, then
  a single present connection domain; a `Skid` stays System overview rather
  than becoming a P&ID. The choice is per module, with **Use default** to
  return. The context line states the current object's type and the active
  connection domain. Electrical lenses share the renderer and are described as
  connectivity views.
- A lens filters presentation only. Hidden objects and connections are counted
  in a notice with **Show all domains**; a selection outside the lens keeps its
  details and says so; highlighted ports hidden by the domain filter are
  reported. Identity, selection, tracing, and connectivity are unchanged.
- Corner counts became the contextual label `N highlighted ports`. Selecting a
  boundary box explains that it shows the module's exposed connections to its
  parent drawing. The inspector opens with type, purpose, parent, connection
  domains, ports, and nets; the raw record moved behind **Technical details**.

Preview: [stand viewer](../out/stand-1/index.html) and
[comparison viewer](../out/stand-1-two/index.html), rebuilt for this step.

Validation: `cargo test --workspace`, the nine graph-operation checks, and all
five Chromium acceptance tests pass. New coverage checks View scoping and
rejection, identity resolution and its fallbacks, lens defaults per assembly
and domain, and that lens projection preserves the underlying graph. Two CLI
tests asserted a literal count of five `</script>` terminators, which the
step 1 theme bootstrap script made stale; they now compare a hostile render
against a clean render of the same design, so they still detect an injected
terminator without hard-coding the template's script count.

Feedback exercise: open `CAB-1` and `W-FIELD-1` and check the default lens and
context line; switch `plant` between System overview and Fluidic system; select
the mixed-domain valve `FV-201` while a single-domain lens is active; select a
`Connections to parent` box inside a module.

Original scope and review criteria:

Give boxes a compact identifier and physical type, with a short purpose only
when supported by authored data. Reuse reliable assembly/part metadata and
provide an honest generic fallback. Resolve how wrapper modules declare their
own physical identity; do not blindly inherit a child's type.

Make the current drawing context prominent, using candidate labels such as
System overview, Harness, Cabinet, PCB schematic, and Fluidic system. Expose
the active connection domain or domains clearly. Prototype a compact lens
control and context label before settling their exact arrangement.

Use declared assembly information for sensible defaults where available, and
allow an explicit view choice. Generic modules and fluidic sheets need a
deliberate metadata/default policy. A `Skid` is not automatically a P&ID.
Initially, electrical lenses may share a renderer; describe them as connectivity
views until specialized drawings exist. Retain object identity and selection
across view changes. Make any hidden-domain context discoverable.

Replace mysterious badges with contextual wording, such as “3 highlighted
ports.” Explain parent-boundary boxes. Start the inspector with type and parent
context, and move raw records behind a technical-details disclosure.

Validate with the cabinet, harness, generic probe module, and mixed-domain valve.

Feedback: Can the user tell what the object is and what kind of drawing is open?
Do lens defaults help? Is any essential context lost when changing views?

### 4. Carry native source documentation into the viewer

Status: implemented; feedback pending.

Authoring decisions (chosen by the user, 2026-09-06): a component is
documented by a `doc=` keyword on its own `Component(...)` call, and
documentation describes the reusable definition, with no call-site note
mechanism for now. Per-instance wording stays with `View(purpose=)`, which is
already computed from config.

Implemented in `pathfinder/crates/pf-graph/src/{model.rs,builder.rs}`,
`pathfinder/crates/pf-eval/src/{lib.rs,globals.rs}`, the viewer
(`model.js`, `app.js`, `index.html`), and the example sources; coverage in
`pf-eval/tests/modules.rs`, `pf-graph/tests/graph.rs`, `viewer/model.test.mjs`,
and `viewer/app.test.mjs`.

- A module's leading string literal becomes its documentation, read from the
  parsed AST exactly as Starlark and Python define a docstring. It attaches to
  the instance being evaluated, so it works for the root, for modules that
  declare assemblies, and for every instance of a repeated definition.
  Comments, later strings, and a loaded library's own docstring are never
  adopted. Standard modules that already had docstrings, such as `Cable.star`
  and `Connector.star`, became documented without further authoring.
- `Component(..., doc="...")` documents a directly declared component. An
  empty value is an error, matching `View`.
- Both paths share one normalization: continuation lines lose their common
  indentation so an indented triple-quoted string reads as written, blank
  lines separate paragraphs, and other line breaks are the author's and are
  preserved.
- Instances carry an optional `doc` field in the graph. It is omitted when
  absent, so earlier graphs load unchanged, and it survives save/load and the
  live refresh path like any other instance data.
- The inspector shows **Documentation** directly under the object's type and
  purpose, as plain-text paragraphs with authored line breaks. Objects without
  documentation show no section. Prose stays off the canvas; the box keeps its
  short authored purpose.
- A comparison whose only difference is documentation says "Only the
  documentation changed. Ports, nets, and connections are unchanged." The
  record still counts as changed, which is honest, but the wording prevents
  reading it as a connectivity change.
- Documented review examples: the stand root, `W-FIELD-1` (harness),
  `@pf/generics/Connector.star` (connector, pre-existing docstring), and the
  mixed-domain valve `FV-201`.

Preview: [stand viewer](../out/stand-1/index.html) and
[comparison viewer](../out/stand-1-two/index.html), rebuilt for this step.
Screenshots: `out/viewer-docs-light.png` and `out/viewer-docs-dark.png` show
`FV-201` selected.

Validation: `cargo fmt --all -- --check`, `cargo clippy --workspace
--all-targets -D warnings`, `cargo test --workspace`, eleven graph-operation
checks, and six Chromium acceptance tests pass. New coverage checks docstring
extraction and dedenting, definition documentation on repeated instances,
absent documentation, library docstrings staying out of the graph, `doc=`
attachment and rejection, graphs saved without documentation, paragraph
splitting, documentation-only change detection, and the browser path from
authored source to inspector including a documentation-only comparison.
The reviewed golden graph was regenerated; its delta is twelve added `doc`
fields and no topology change.

Open presentation choice: documentation is rendered as plain text. A small
Markdown subset was not adopted; nothing in the current examples needed it.
Search still matches paths, tags, part numbers, and identity, not prose, so
that every result row can be explained by what it shows.

Original scope:

Implement a small end-to-end documentation path: source → evaluator → saved
graph → offline viewer. Extract a module's native leading docstring and make it
available on its evaluated instances, including modules declaring assemblies.
Provide an explicit, ergonomic way to document directly declared components.

Before implementing the authoring API, inspect the parser's docstring support
and show concrete module and component examples. A component call does not
automatically have a native function/module docstring; choose its attachment
syntax deliberately. Resolve reusable definition documentation versus optional
instance-specific notes, ownership, and precedence without implicit attachment
of arbitrary neighboring strings or comments.

Place documentation prominently in the selected object's details. Keep long
prose off the canvas; a short authored summary may support identification.
Use readable paragraphs and preserve useful whitespace. Plain text versus a
small Markdown subset is an open presentation choice. Render source text safely
and preserve the single-file offline artifact. Old graphs without documentation
must still open normally.

Document the stand root, harness, connector, and one mixed-domain component as
review examples. Verify extraction and attachment, repeated module instances,
multiline text, absent docs, old graph loading, and live documentation updates.
Define how documentation-only changes appear in comparisons without suggesting
that connectivity changed.

Feedback: Is documentation pleasant to author where the hardware is defined?
Does the viewer put it where the user expects? Are summaries and full prose
balanced? Is reuse versus instance-specific documentation understandable?

### 5. Draw individual connections and open up what they carry

Status: implemented; feedback pending.

Review feedback that prompted this step (2026-09-06). The user reported that
`Field` appeared on wires everywhere without any statement of what it meant;
that net identifiers such as `plant/JB-1/net:io%2Ertd[0].n` were hard to read;
that it was hard to tell what a cable or connection actually contained, and
asked for "a more open system where more of what is inside a connection" is
visible; and that a junction box should land its wiring on a terminal rather
than a connector, to show connections that differ but share one potential.
Asked how far to unfold, the user answered: in a cabinet, harness, or other
electrical view, show every individual electrical connection, bundling only
where a connection goes between products.

Decisions: a product is an instance that declares an assembly. The sheet's own
boundary is not a product, so leads unfold there too — this was left to the
implementer and is the first thing to review. No manual bundle/conductor toggle
for now.

Implemented in `pathfinder/viewer/{model.js,app.js,index.html}`, the evaluator
(`pf-eval/src/{lib.rs,interfaces.rs}`), and the example and standard sources.

- Drawings project to leads: one contact carrying one net. A connection stays
  bundled only when it reaches a product whose internals are drawn elsewhere;
  everything inside the product being drawn is one line per conductor, named
  after the circuit its two contacts agree on, falling back to the net name
  rather than to a pin letter. Interface names no longer label single wires.
- Bundled lines say what they are: `Field · 8 wires`, `W101 · 2 wires`.
- Edge-only hardware that links exactly two things folds into its connection;
  everything else stays a box. A cable or tube becomes a line, while a terminal
  strip stays a place. This replaced the old rule, which folded any edge-only
  module and would have hidden a strip in its own drawing.
- Each io group of the drawn module gets its own `to parent` box, so a harness
  leaves the sheet at both ends instead of folding back into one off-page box.
- The graph is laid out twice: once to learn the order of the boxes, once with
  every contact moved to the side facing what it connects to. Wires no longer
  double back around their own box.
- Clicking a line selects the connection itself rather than one arbitrary net
  or segment inside it. Its details give the carrier and the carrier's
  documentation, both endpoints in context, the interface when bundled, and a
  row per conductor with colour, gauge, length, kind, and its nets. A folded
  module can be opened from there as its own drawing.
- Net identifiers compose readably: `io.rtd[0].p` instead of `io%2Ertd[0].p`.
  Escaping now applies only to authored text, so authored dots and percent
  signs are still escaped and cannot collide, while Pathfinder's own separators
  stay intact. Net links in the inspector show the net name and keep the full
  identifier in their tooltip.
- The example gained `strip.star`: the cabinet lands connector X10 on terminal
  strip X1, and the junction box has no plug at all, so the harness arrives as
  flying leads on strip X2. Terminals moved inside their strip, so the tree
  shows one collapsible `X1` instead of eight `X1-*` siblings that read like
  nets. The standard `Cable.star` now declares its own `View` identity.

Preview: [stand viewer](../out/stand-1/index.html) and
[comparison viewer](../out/stand-1-two/index.html). Screenshots:
`out/viewer-{harness,cabinet,junction}.png` and
`out/viewer-connection{,-dark}.png`.

Validation: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`,
twelve graph-operation checks, and seven Chromium acceptance tests pass. New
coverage checks conductor-level projection and product bundling, strips staying
boxes while cables fold, conductor listings with their physical facts, readable
net identifiers with authored dots still escaped, and the browser path from a
drawn wire to its connection details and the carrier's own drawing. The stand
changed shape, so the reviewed golden graph was regenerated: 58 instances, 140
ports, 54 segments, and the same 26 nodes; the documented probe-to-card route
is now 14 ports and 6 segments.

Feedback exercise: open `W-FIELD-1` and follow one circuit from `cab · to
parent` through the connector to its core; click a `W1 · …` line and read what
it carries, then open the cable's own drawing. Compare `CAB-1` and `JB-1`:
both land on strips, one behind a plug and one on flying leads. Then look at
`plant` and check that product-to-product wiring is still bundled.

Open questions: whether the sheet boundary should stay unfolded; whether a
manual bundle/conductor override is wanted after all; whether a probe module
carrying a Part should count as a product, which would bundle `W101` rather
than drawing its two cores.

#### 5a. Lead ends, opening folded connections, and following a potential

Second review, 2026-09-07. The user asked how a harness can have only one
connector; noted that the `W10X` cables appear in the tree but cannot be opened
from the drawing, and asked whether they should be components at all; and said
the tracing feature should work like KiCad — click or tap a connection and see
it highlighted through modules, assemblies, and components — rather than
through a two-field form. Chosen: give the flying-lead end visible terminations,
and make a click follow the potential with the route finder moved out of the
way.

- `leads.star` crimps a ferrule onto every core, so `W-FIELD-1` now reads
  connector, cable, lead ends. Each ferrule joins two connections at one
  potential exactly as a terminal does, so the documented route grew by one
  segment. The harness kept its single plug: the cabinet end is a connector,
  the junction-box end is crimped leads on a terminal strip.
- `View(draw = "box" | "connection")` lets an author decide how a module is
  drawn. Without it, the lead ends folded into eight splice dots between two
  folded connections. The default rule is unchanged.
- A drawing never folds away everything it contains, so opening a cable shows
  the cable rather than an empty sheet, and an io group with nothing attached
  is no longer drawn as an empty off-page box.
- Double-clicking a folded connection opens the carrier's own drawing, like
  double-clicking a module box. The inspector's **Open connection drawing**
  action remains.
- Clicking any wire, contact, or connection follows its whole potential through
  every module, assembly, and component, as clicking a port already did; the
  inspector reports "16 ports across 9 objects" and Escape clears it. The
  route finder moved into a collapsed **Route between two ports** disclosure
  that opens itself when **Use as start** or **Use as end** feeds it.
- A followed potential is drawn in its own colour rather than as thicker lines,
  because weight alone was easy to miss. Wires, contacts, box outlines, and the
  descendant-port badges all take it. Comparison colours keep priority, so a
  highlighted added or removed record stays green or red and gains weight
  instead; nothing loses its meaning.
- The probe layout pass runs without edge labels: free port placement with
  junction-sized nodes made the layouter throw, which blanked the canvas. A
  failed probe pass now falls back instead of losing the drawing.

Validation: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`,
twelve graph-operation checks, and seven Chromium acceptance tests pass, with
new coverage for potential following, Escape, the collapsed route finder,
double-click opening, lead ends as a declared place, and cable drawings keeping
their contents. Golden graph regenerated: 67 instances, 156 ports, 62 segments,
26 nodes; the documented route is 16 ports and 7 segments. Previews rebuilt;
screenshots in `out/viewer-{overview,harness,cabinet,junction,cable}.png` and
`out/viewer-connection{,-dark}.png`, the last two with a followed potential.

### 6. Add an attachable, extensible symbol library

Status: implemented; feedback pending.

Review direction, 2026-09-07: the user prefers two independent symbols when a
component has both fluidic and electrical connections, grouped only by an outer
box. Each single-domain view should stay clean. This supersedes the combined
valve/coil drawing in the uncommitted prototype and moves the overview experiment
from step 8 into this step.

Implemented in the graph schema/builder/validation, evaluator globals/values and
`View`, `std/symbols.star`, `std/generics/Connector.star`, the viewer, and stand
sources. Authoring examples and the reference are in `pathfinder/README.md`.

- `symbol(name, size=, draw=, anchors=, doc=)` defines project or bundled line
  art. `Component(symbol=)` and `View(symbol=)` attach it to existing physical
  instances. Calling a definition binds named anchors to actual pins or module
  IO leads; unbound names match directly. A dictionary selects domain/lens
  representations without defining more hardware.
- The bundled examples cover terminals, configurable connectors, tanks with
  configurable thermowells, valves, and coils. Paths are authored here and
  painted with the viewer palette; they make no standards-compliance claim.
  Referenced definitions are deduplicated in the graph and embedded offline.
- Mixed components have independent domain drawings within one overview box.
  `FV-201` and `VV-202` attach `{"fluidic": Valve, "electrical": Coil}`. The
  overview draws both; each pure domain draws only its own symbol, with its
  own geometry and anchors. Electrical context lenses can override their symbol
  independently. Modules with domain attachments use the same grouping.
- A group preserves one physical identifier, inspector, tree entry, and
  selection. Tracing highlights the relevant domain drawing and real contacts;
  there is no connecting stroke or implied continuity between the two symbols.
- Anchor positions remain fixed during layout. The overview extends each
  symbol's contacts to the enclosing frame; top/bottom anchors receive separate
  layout lanes. Single-domain drawings use the symbol's original anchor positions.
- Unmatched contacts or a missing definition retain a labelled fallback and
  inspector explanation. Within a mixed group, only the affected domain falls
  back, so it cannot remove the other drawing or hide its own contacts. Mixed
  components without attached art use labelled domain boxes.
- Authoring rejects malformed geometry, unknown anchors, explicit bindings to
  nonexistent component pins, and conflicting definitions with the same name.
  Old graphs without symbol fields still load. Shared geometry changes mark
  their users in comparisons; removed hardware retains its old geometry.
- Lens switches update the inspector's drawing explanation as well as the
  canvas, preserving selection and tracing.

Preview: [stand viewer](../out/stand-1/index.html) and
[comparison viewer](../out/stand-1-two/index.html). Screenshots:
`out/viewer-symbol-group-{light,dark}.png`,
`out/viewer-symbol-{fluidic,electrical}.png`,
`out/viewer-symbol-sheet-{fluidic,electrical}.png`, and
`out/viewer-symbol-overview.png`.

Validation: formatting and clippy checks, all workspace Rust tests (including
four new symbol tests), sixteen graph-operation checks, and eight Chromium
acceptance tests. Coverage includes symbol serialization, independent domain
bindings, custom geometry and lens overrides, missing/incomplete symbols,
legacy graphs, unchanged tracing/topology, comparisons, lens switching, shared
selection, domain-specific highlights, offline use, and live refresh. Light and
dark grouped symbols and both pure drawings were visually reviewed. The golden
graph delta is 23 symbol attachments and six definitions; all existing physical
records and topology are unchanged (67 instances, 156 ports, 62 segments,
26 nodes).

Feedback exercise: select `FV-201`, switch between System overview, Fluidic
system, and Electrical, then follow `A1` in the overview. Does the shared box
communicate one physical valve while keeping its two representations clear?
Compare the terminal strip and harness connector symbols as well. Group layout
is automatic; manual positioning and reviewed specialized notation remain for
later pilots.

Original scope:

Prototype a small vector symbol library and an author-facing reference mechanism
for selecting a symbol on a component. Choose the asset format, storage, and
attachment syntax using working source examples before broadening the API.
Support project-defined symbols alongside bundled ones and retain a labelled
box fallback when no suitable representation is available.

Model symbols as presentations of existing instances. Define named connection
anchors and explicit bindings to real ports or interfaces. Keep symbol geometry
separate from topology: a drawing must not invent continuity, flow, or behavior.
Handle unknown symbols or invalid bindings with useful diagnostics and a
recoverable representation. Bundle required assets into the offline viewer.

Allow different representations per lens/domain for the same physical component.
Begin with a connector, terminal, tank, and solenoid valve. The valve is the
test case for electrical and fluidic symbols sharing one identity. Review
symbol conventions and asset licenses before claiming standard P&ID/electrical
notation. Avoid committing to a large library before these examples work.

Verify anchor routing, selection and tracing, both palettes, missing symbols,
old graphs, and custom project symbols. New rendering must preserve existing
graph connectivity and comparison behavior.

Feedback: Are symbols recognizable? Is attaching or customizing one easy?
Can the user still identify and explore the object? Does the model accommodate
unusual components without forcing a new hardware taxonomy?

#### 6a. Review every component and correct shared visual defects

Status: implemented; feedback pending.

The user reported that many components looked visually buggy and requested a
review of all of them. The [component review](archive/viewer-component-review.md) records
the complete inventory, findings by component family, previews, and reproduction
commands. Reviewed the default stand (67 instances, 19 drawings) and the
maximum eight-probe stand (137 instances, 47 drawings).

- Fixed phantom parent-boundary boxes in pure lenses, collective boundary
  selection on module entry, and highlighting unrelated boundary fields.
- Used fixed symbol anchors and real through-segments to place opposite ends
  consistently. Sorted generic contact rows and connector bindings to avoid
  needless permutations at plugs and strips. This changes layout only.
- Redrew connectors with legible contact rows, added compact ferrule symbols,
  and exposed actual internal conductors in opened cable components. Following
  one connector contact no longer recolors all its circuits.
- Reserved caption/highlight space, wrapped purposes, made symbol captions
  clickable, moved tank captions clear of top anchors, widened tank label
  space, and reduced mixed-domain fallback boxes while keeping labels clear.
- Added `viewer/visual-review.mjs` to capture every module/domain through the
  actual UI and generate component galleries, complete drawings, and an error
  inventory. Both default and eight-probe runs reported zero rendering errors.

Preview: [stand viewer](../out/stand-1/index.html),
[component gallery](../out/component-review/index.html), and
[eight-probe gallery](../out/component-review-eight/index.html).
Validation: all workspace Rust tests, 18 model checks, and 10 browser checks pass,
including dense label-overlap and connection-endpoint checks. Reviewed the
presentation-only golden delta: twelve symbol attachments changed or added,
connector/tank geometry updated, and one ferrule definition added. Connectivity
is unchanged. Step 7 remains unstarted pending visual feedback.

### 7. Refine contextual information and connection exploration

Status: not started.

With identity, docs, and symbols available, tune the information hierarchy across
canvas and inspector. Present what an object is, its purpose, its parent, and
its connections before optional properties and raw technical data.

Make tracing available when useful without permanently occupying the inspector.
Explain connections using endpoint context and distinguish a port, bundle,
cable, conductor, and fluidic line. Decide which labels appear by default,
on selection, or in expanded details using actual crowded drawings.

Validate by inspecting a valve, connector, and cable, then following the
existing probe-to-card trace across assemblies. Retain access to folded cables
and their documentation. Check comparison and previous-snapshot exploration.

Feedback: Does each visible element have an understandable purpose? What still
requires opening raw records? What can be removed from the default view?

### 8. Develop specialized drawings through separate pilots

Status: deferred until earlier feedback; split into individual implementations.

- Fluidic pilot: the GN2 process chain with reviewed P&ID symbols and legible
  process connections.
- Harness pilot: connector faces, pin identity, cable cores, and endpoint mapping.
- Cabinet pilot: terminals, cards, and wiring organized for electrical reading.
  Physical cabinet placement is a separate future concern.
- PCB pilot: board-level electrical symbols and nets using an appropriate small
  example. PCB layout/CAD is outside this exploration plan.
- Overview grouping: implemented in step 6 following user feedback. Refine its
  automatic layout if the review calls for it.

Review each pilot before generalizing it. Decide whether automatic lens changes
on entry are welcome based on experience with the early explicit controls.
Independent domain drawings grouped by physical identity are now the chosen
overview direction for mixed components; specialized notation remains open.

## Implementation map and validation

- [Viewer template/styles](../pathfinder/viewer/index.html)
- [Viewer interactions/rendering](../pathfinder/viewer/app.js)
- [Graph projection/search/tracing](../pathfinder/viewer/model.js)
- [Graph schema](../pathfinder/crates/pf-graph/src/model.rs)
- [Evaluator](../pathfinder/crates/pf-eval/src/lib.rs) and its module/global helpers
- [Runnable stand](../examples/stand-1/README.md)
- [Browser checks](../pathfinder/viewer/app.test.mjs) and
  [graph-operation checks](../pathfinder/viewer/model.test.mjs)

Build a review artifact from the repository root:

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star -o out/stand-1
```

Open `out/stand-1/index.html`; the viewer template is not a runnable preview.
Use the [check commands](../pathfinder/README.md#checks) for test setup.
Run checks proportional to each change: visual review for styling, existing
browser coverage for interactions, and focused evaluator/serialization tests
plus relevant Rust checks for new source or graph fields. Update fixtures only
when the changed contract is intentional.

Preserve offline use, stable physical identities, actual port connectivity,
tracing, comparison snapshots, and live updates throughout this work.

## Progress and decisions

| Date | Step | Implementation / validation | Feedback / next action |
| --- | --- | --- | --- |
| 2026-09-06 | Planning | Repository inspected; plan recorded. No viewer changes. | User requested flat styling, clear hierarchy, source docs, attachable symbols, and early drawing lenses. Start step 1; collect feedback before step 2. |
| 2026-09-06 | Step 1 | Both palettes implemented; stand and comparison previews generated; browser and graph checks passed. See step 1 for files and validation. | Awaiting feedback on palette comfort, contrast, typography/density, and accent use. Step 2 has not started. |
| 2026-09-06 | Step 1 typography | Switched the interface font stack to JetBrains Mono, including the installed Nerd Font variant; applied it to prose and controls as well as existing monospace labels. | User likes the visual refresh; JetBrains Mono trial awaiting feedback. Step 2 has not started. |
| 2026-09-06 | Step 1 accepted | User: “very nice, love it lets continue”. | Keep both palettes and JetBrains Mono; proceed to navigation. |
| 2026-09-06 | Step 2 | Tree navigation and contextual search implemented; previews rebuilt; all five browser tests and graph-operation checks passed. | Awaiting navigation feedback. Step 3 has not started. |
| 2026-09-06 | Step 3 | `View()` metadata, identity resolution, drawing lenses, contextual counts, and the reorganized inspector implemented (commit `3578d36`), then recorded here. | Awaiting identity/lens feedback. |
| 2026-09-06 | Step 3 follow-up | Two stale CLI script-count assertions fixed; full `cargo test --workspace`, graph-operation, and browser checks pass; both previews rebuilt. | Step 4 needs one decision on component documentation syntax before implementation. |
| 2026-09-06 | Step 4 decisions | User chose `doc=` on `Component(...)` and definition-level documentation only. | Implemented directly afterwards. |
| 2026-09-06 | Step 4 | Module docstrings, `Component(doc=)`, the graph `doc` field, and inspector documentation implemented; golden graph regenerated; all Rust, graph-operation, and browser checks pass; previews and screenshots rebuilt. | Awaiting documentation feedback. |
| 2026-09-06 | Step 4 review | User feedback: unexplained `Field` labels, unreadable escaped net IDs, opaque cables, terminals preferred in the junction box, and a request to see every electrical connection inside a product. | Became step 5; symbol library moved to step 6. |
| 2026-09-06 | Step 5 | Conductor-level drawings, product bundling, connection details, readable net IDs, terminal strips, and the two-pass layout implemented; golden graph regenerated; all checks pass. | Awaiting feedback, especially on boundary unfolding. |
| 2026-09-07 | Step 5 review | User asked why the harness has one connector, could not open cables from the drawing, and wanted KiCad-style click-to-follow tracing. | Chose visible lead ends and click-follows-potential; recorded as 5a. |
| 2026-09-07 | Step 5a | Crimped lead ends, `View(draw=)`, folded-connection opening, potential following with Escape, and the collapsed route finder implemented; golden graph regenerated; all checks pass. | Awaiting feedback. Step 6 has not started. |
| 2026-09-07 | Step 6 | Continued the uncommitted symbol prototype with independent domain drawings, shared overview frames, bound anchors, per-domain fallbacks and highlighting, comparison support, authoring docs, and rebuilt previews. Rust, model, and browser checks pass; topology unchanged. | User chose separate electrical/fluidic symbols for one physical component. Implementation ready for visual feedback; step 7 has not started. |
| 2026-09-07 | Step 6a visual review | Audited all default and eight-probe drawings; corrected shared layout, labels, symbols, boundary selection/highlighting, and cable internals. Added reproducible visual galleries; Rust, 18 model, and 10 browser checks pass. | User requested review of every component's visuals. Corrections ready for feedback; step 7 remains unstarted. |
| 2026-09-07 | Step 6b controls review | Removed the Locate button (selection already reveals and scrolls to its row), reduced the lenses to System overview, Electrical, and Fluidic system, and split the inspector's port list by connection domain. Golden graph regenerated; Rust and 30 viewer checks pass. | User found Harness/Cabinet/PCB indistinguishable from Electrical and Locate redundant. `View(lens=)` and symbol view keys now accept only the three remaining lenses. |


When resuming, read this plan, check the latest feedback and repository state,
and continue the next unfinished step. Update this record before handing back
a preview so the next session does not depend on chat history.
