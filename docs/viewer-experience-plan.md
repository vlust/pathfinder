# Pathfinder viewer experience plan

Created: 2026-09-06. Status: step 1 accepted; steps 2, 3, and 4 implemented,
awaiting feedback.

This is the working plan for improving design exploration after v0. It records
the user's direction and feedback checkpoints so work can continue across
sessions. The [completed v0 plan](plan.md) remains a historical record;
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

Current next action: review steps 2, 3, and 4 in the rebuilt previews.
Step 5 (symbol library) has not started.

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
  thicker highlighted connections retain domain/comparison colors. Drawing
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

### 5. Add an attachable, extensible symbol library

Status: not started.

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

### 6. Refine contextual information and connection exploration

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

### 7. Develop specialized drawings through separate pilots

Status: deferred until earlier feedback; split into individual implementations.

- Fluidic pilot: the GN2 process chain with reviewed P&ID symbols and legible
  process connections.
- Harness pilot: connector faces, pin identity, cable cores, and endpoint mapping.
- Cabinet pilot: terminals, cards, and wiring organized for electrical reading.
  Physical cabinet placement is a separate future concern.
- PCB pilot: board-level electrical symbols and nets using an appropriate small
  example. PCB layout/CAD is outside this exploration plan.
- Overview experiment: one box containing both valve and coil representations,
  exposing the two domains while preserving one component identity.

Review each pilot before generalizing it. Decide whether automatic lens changes
on entry are welcome based on experience with the early explicit controls.
The combined overview is an experiment, not a committed default for all objects.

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
| 2026-09-06 | Step 4 | Module docstrings, `Component(doc=)`, the graph `doc` field, and inspector documentation implemented; golden graph regenerated; all Rust, graph-operation, and browser checks pass; previews and screenshots rebuilt. | Awaiting documentation feedback. Step 5 has not started. |

When resuming, read this plan, check the latest feedback and repository state,
and continue the next unfinished step. Update this record before handing back
a preview so the next session does not depend on chat history.
