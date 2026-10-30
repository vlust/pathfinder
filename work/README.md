# Open work and roadmap decisions

Initial audit: 2026-09-14 at `adddf8a`. Implementation update: 2026-09-18.
R1 and R2 are implemented in the working tree and ready for product review.
The original folder cleanup covered all eleven documents from `docs/` and `doc/`;
no archived documentation has been discarded and upstream comparisons were not refreshed.

R1 adds scoped Validation, structured finding coverage, independent snapshot
verdicts, filtering/export, explicit subject navigation and stale-build reporting.
R2 generalizes report dispatch/state, removes obsolete viewer projection/default
aliases while retaining authored metadata compatibility, updates help/references,
and captures all four destinations in both themes. See the
[review walkthrough](../examples/validation-review/README.md) and
[implementation record](viewer-views-implementation-plan.md#f-scoped-validation).

Validation: 133 Rust tests and 92 viewer checks (45 model, 47 Chromium) pass;
formatting and Clippy with warnings denied pass. The capture tool produced
32 view/theme captures across four module scopes with no rendering errors.
Light, dark, narrow and stale-build screenshots were reviewed.

R3 (bench tables) and R4 (one real connector/harness pilot) are the next suggested
candidates if the harness workbench remains the focus. They are not authorized
by the R1/R2 implementation request. Use the remaining IDs to keep, defer or drop
items; completed implementation is distinct from product feedback acceptance.

## Remaining implementation candidates

| ID | Work | What exists / what remains | Recommendation and useful finish line |
| --- | --- | --- | --- |
| R1 | Scoped Validation — views stage F | **Implemented 2026-09-18.** Scoped findings/diagnostics, structured subjects and coverage, correct verdict states, filters with full-scope summary, snapshots, JSON export, explicit Locate/Open and stale-build reporting. | Ready for review using the [Validation example](../examples/validation-review/README.md). |
| R2 | Viewer migration cleanup — stage G | **Implemented 2026-09-18.** Independent report state/dispatch, shared finding cards, obsolete projection/default aliases removed, help and documentation updated, four-view capture tooling in both themes. Legacy authored metadata remains readable. | Ready for review; screenshot inventory and existing compatibility/browser checks pass. |
| R3 | Bench cut and termination tables — harness milestone 4 remainder | Scoped BOM, CSV export, CLI `connections`/`cutlist`, and inspector connection details exist. Dedicated assembly-scoped cut/termination tables do not. | **Keep if bench use matters.** Identify connector/cavity/contact, conductor, colour/gauge, opposite end, cut/route lengths and findings in selectable rows. Reuse R1's scope semantics and existing CLI reports. |
| R4 | Sourced connector family and fuller assembly validation — milestone 2 remainder / milestone 5 | `demo-4` is explicitly invented. Mating correspondence, accepted wire-size/insulation checks and route checks already exist. Installation identity, separately purchased contacts/accessories, permitted multiple-wire termination, explicit spare/completeness rules and length/allowance policy remain incomplete. | **Keep one real pilot.** Model one reviewed product family and a small branched harness, then demonstrate wrong key/contact/wire/double-termination and missing-data cases. Defer broad ratings, bend/fill/thermal rules and tooling instructions until the pilot supplies the required data. |
| R5 | Inspector and trace readability — experience step 7 | Identity, source docs, port tables, potential following and physical previews already exist; later Assembly/BOM work covers some original requests. There is no recorded completion of the dedicated polish pass. | **Keep only concrete defects after a short review.** Inspect a valve, connector and cable, then trace probe to card across scopes and a previous snapshot. Decide labels, endpoint context and detail hierarchy from that exercise. |
| R6 | Specialized drawings — experience step 8 remainder | Harness faces, Loom, Assembly bundles and cabinet/board placement examples exist. Reviewed P&ID notation, a focused cabinet electrical drawing and board schematic pilot remain separate possibilities. A placement proof is not PCB copper rendering. | **Choose one pilot tied to actual use.** Do not carry the old harness pilot as wholly unstarted or build all disciplines at once. |
| R7 | Product photos and offline assets | Inline vector representations and clickable contact regions exist; photo loading, bundling, library-relative resolution, watch updates and snapshot preservation do not. | **Defer unless physical identification needs photos.** Start with one offline PNG/JPEG and optional contact overlay. Treat 3D rendering as a separate decision under R12. |
| R8 | Drawing/print and manufacturing exports | Offline HTML, BOM CSV, CLI reports and developer SVG/PNG capture exist. An integrated drawing/print export workflow, PDF/print templates and a broader manufacturing export suite do not. | **Keep only a named artifact someone will use**, such as a bench wiring sheet or printable loom. Choose the output and required fields before committing to format parity. |
| R9 | Additional colour schemes and gauge conversion | Solid/striped colours and sourced DIN 47100 rows 1–44 exist. Further DIN rows and other schemes, AWG/mm² conversion and secondary-unit presentation remain. | **Defer until a chosen cable/contact requires them.** Numeric conversion alone must not imply manufacturer approval. The old comparison's claim that only a fixture palette exists is stale. |
| R10 | Pathfinder editor/language support | Zed tasks, evaluator diagnostics, explicit pin parameters and import resolution exist. There is no Pathfinder language server for unsaved buffers, completion, hover or navigation. | **Consider separately from viewer work.** A small first slice is source/import navigation and pin/module signature completion; full assembly diagnostics still need an entrypoint/configuration. |
| R11 | Purchased versus exploded BOM policy | The viewer and CLI count every recorded `Part`, including an assembly's own part and its children. There is no authored purchased-assembly suppression policy or report control. | **Defer until procurement needs it.** Decide the authored policy and keep CLI/viewer quantities consistent; this is an extension, not unfinished scoped BOM. |
| R12 | Interactive layout and CAD/PCB integration | Source-authored 2D placements/routes and bound contacts exist. Drag editing/source writeback, automatic physical placement/routing, actual PCB import/tracks/layers, general CAD adapters and 3D providers do not. | **Defer as separate projects.** Pick one workflow and its identity/unit/revision contract before expanding the viewer. These were explicit non-goals of the current views plan. |
| R13 | Harness instructions and test procedures | Connectivity provides a foundation, but there is no passive-harness test-program generator, revision/unit/run-linked measurement model, instruction-authoring engine or live instrument control. | **Defer beyond the physical pilot.** If kept, begin with expected continuity/isolation for a defined passive harness; results must remain separate from intended connectivity. |

## Evidence and dependencies

- **R1–R2:** [views contract, sections 9–10](viewer-views-implementation-plan.md#9-validation-at-every-scope);
  [viewer destinations and dispatch](../pathfinder/viewer/app.js),
  [finding ownership and verdict helpers](../pathfinder/viewer/model.js),
  [Finding schema](../pathfinder/crates/pf-graph/src/model.rs), and
  [current capture tooling](../pathfinder/viewer/visual-review.mjs).
- **R3–R4, R7–R9, R12–R13:** [harness plan](harness-tooling-plan.md) and
  [dated WireViz comparison](wireviz-coverage.md), checked against
  [CLI reports](../pathfinder/crates/pf-cli/src/lib.rs),
  [mating/contact checks](../pathfinder/crates/pf-graph/src/review.rs),
  [harness analysis](../pathfinder/crates/pf-harness/src/lib.rs),
  [demo connector family](../libraries/hardware/connectors.star),
  [representation helpers](../pathfinder/std/representations.star), and
  [colour schemes](../pathfinder/std/colours.star).
- **R5–R6:** [experience steps 7–8](viewer-experience-plan.md#7-refine-contextual-information-and-connection-exploration),
  read alongside the later [Assembly implementation](../pathfinder/viewer/assembly.js)
  and [placement examples](../examples/assembly-placements/README.md).
- **R10:** [authoring guide and language-server boundary](../docs/authoring.md#the-next-editor-boundary).
- **R11:** [BOM counting contract](../examples/bom-review/README.md#purchased-assemblies)
  and [implemented BOM model/table](../pathfinder/viewer/bom.js).

R1 presents existing engineering checks; R4 expands what those checks can prove.
Neither substitutes for the other. R3 can reuse the scoped reporting foundation;
R4 supplies useful real-world acceptance cases for R1 and R3. R7, R8, R10 and R11
can be chosen independently. R12 is not required to finish the current viewer plan.

## Strategic questions retained in the permanent design notes

The [vision](../docs/vision.md) and [connectivity design](../docs/pathfinder.md)
describe a broader end state. Keeping these documents does not place all their
ideas on the delivery roadmap. Their open directions can be decided separately:

| ID | Direction | Decision needed before implementation |
| --- | --- | --- |
| S1 | Device/channel contracts, tag-derived signals, telemetry mapping and bus/firmware exports | Choose one device/transport and a channel-to-tag mapping proof. Settle stable device identity versus allocated address, naming collisions and resolution of untagged channels. |
| S2 | Conditional component behaviour and simulation | Define where a trace stops and how relay/valve state permits continuity. Choose whether simulation models are component attachments or a parallel library. |
| S3 | Composite hardware/software modules | Define channel ownership, software placement, execution ordering and timing; depends on the device/signal contract. |
| S4 | Geometry/as-built/calibration overlays | Define instance-path identity, source revisions and leaf-only updates versus re-evaluation of derived values. Use this as the CAD seam if CAD work is retained. |
| S5 | End-to-end harness design automation | Decide which connector/core allocations may be derived from intent, and which routing and bundle decisions remain authored. |
| S6 | Broader type and engineering rules | Decide whether interface typing needs adapters beyond today's nominal checks, and scope dimensional units, operating-current/gauge and fluidic medium/pressure validation to a concrete design. |

These are design proposals, not evidence of implementation in progress. The
eight older open questions and harness-automation question in the design notes
are covered above; some have working defaults but still lack a general decision.

## Completed work and likely deletion candidates

- **v0 phases 0–6:** complete. [Original plan](archive/plan.md) is historical;
  current commands and language contracts live in `pathfinder/README.md`.
- **Viewer experience steps 1–6, 5a and 6a:** implemented. Step 1 is explicitly
  accepted; later feedback records are incomplete. This is review history,
  not six unfinished implementation tasks. Once R5/R6 are accepted or dropped,
  the long [experience log](viewer-experience-plan.md) is a deletion candidate.
- **Views stages A–E:** committed. `89b4b44` introduced shared controls,
  `c764246` the boundary read model, subsequent commits the harness bundles,
  `76062c6` detailed Assembly, and `adddf8a` scoped BOM. Do not schedule them again.
- **Harness milestones 1 and 3, and most of 2:** implemented. Preserve the
  sourced-family/asset exceptions in R4/R7; do not call all of milestone 2 done.
- **Component visual correction report:** [archived](archive/viewer-component-review.md).
  The corrections and capture script remain in code; the report is a strong
  deletion candidate if its old audit record is no longer useful.
- **Stage E handover:** [archived](archive/viewer-views-handover.md). Its pending
  commit and obsolete capture-control instructions are superseded. Strong
  deletion candidate; the relevant F/G contract survives in the views plan.
- **WireViz snapshot:** [moved to work](wireviz-coverage.md). Once R7–R9 and the
  manufacturing scope are decided, retain only if ongoing comparison is useful.

Nothing in this list has been deleted. The archived documents remain available
for inspection and eventual removal; Git also preserves their history.

## Documentation disposition

| Original path | Current location | Reason |
| --- | --- | --- |
| `docs/vision.md` | Unchanged | Lasting product vision; not a delivery commitment |
| `docs/pathfinder.md` | Unchanged | Conceptual architecture and explicit future design questions |
| `docs/authoring.md` | Unchanged | Current authoring conventions and editor limitations |
| `docs/module-boundaries.md` | Deleted with kernel v1 | `expose()` is gone; a boundary is derived ([kernel](../docs/v2/kernel.md)) |
| `docs/plan.md` | [work/archive/plan.md](archive/plan.md) | Completed milestone history |
| `docs/viewer-component-review.md` | [work/archive/viewer-component-review.md](archive/viewer-component-review.md) | Completed dated review |
| `doc/viewer-views-handover.md` | [work/archive/viewer-views-handover.md](archive/viewer-views-handover.md) | Superseded session handover |
| `docs/viewer-experience-plan.md` | [work/viewer-experience-plan.md](viewer-experience-plan.md) | Feedback log with partly superseded future work |
| `docs/harness-tooling-plan.md` | [work/harness-tooling-plan.md](harness-tooling-plan.md) | Partial implementation and proposed milestones |
| `docs/wireviz-coverage.md` | [work/wireviz-coverage.md](wireviz-coverage.md) | Dated comparison and gap analysis |
| `doc/viewer-views-implementation-plan.md` | [work/viewer-views-implementation-plan.md](viewer-views-implementation-plan.md) | Current detailed F/G proposal |

`doc/` is now empty and removed. Repository Markdown links were updated for the
moves. `notes.md` and generated `out/` artifacts were outside the requested
folder cleanup and remain in place; this is not an exhaustive triage of that
separate scratch list.
