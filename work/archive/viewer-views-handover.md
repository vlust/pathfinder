# Viewer views handover — 2026-09-10

Archived 2026-09-14: superseded handover. Stage E was committed as `adddf8a`;
there is no pending BOM commit. `visual-review.mjs` already drives the Domain
toggles, although it still captures component drawings rather than every view.
The instructions and test results below describe the 2026-09-10 handover only.
Resume from the [current views plan](../viewer-views-implementation-plan.md) and
[decision inventory](../README.md), not the old commit instruction below.

Continue [viewer-views-implementation-plan.md](../viewer-views-implementation-plan.md),
stage F (scoped Validation). Stage E is finished but **not yet committed**; the
plan calls for separate reviewable increments, so commit E before starting F.

## Committed

`76062c6` — **Show authored placements and physical contacts in detailed Assembly
views**. Stage D plus its expanded review examples. Walkthrough:
`examples/assembly-placements/README.md`.

## Uncommitted stage E work — complete and verified

Scoped BOM. Everything below is implemented, tested and reviewed; it is waiting
only on a commit.

- `pathfinder/viewer/bom.js` (new): snapshot-specific `Part` inventory; inclusive
  subtree grouping by full part metadata under the nearest owning assembly;
  per-instance domain relevance applied before grouping; current/previous
  quantities and deltas; partial length subtotals; sortable, expandable tables;
  CSV export; constituent inspection.
- `pathfinder/viewer/app.js`: BOM destination, remembered last drawing, per-scope
  report sort/expansion/scroll state held apart from the drawings' viewports,
  BOM selection, explicit Locate, report dispatch, hidden drawing controls.
- `pathfinder/viewer/index.html`: report host, BOM button, table styling, help
  text for BOM and for what domain toggles mean in a report, embedded `bom.js`.
- `pathfinder/viewer/inspector.js`: dispatch BOM selections to constituent
  details and suppress the physical preview for aggregate selections.
- `pathfinder/crates/pf-cli/src/lib.rs`: embeds `bom.js` in the offline HTML.
  CLI BOM semantics and output are unchanged.
- `examples/bom-review/` (new): nested assemblies, a dual-domain valve, fluidic
  hardware, unclassified material, repeated connectors, two cuts of one wire
  stock with only one recorded length, and a `spec` config for re-specifying
  that stock. `README.md` is the click-by-click review walkthrough.
- `pathfinder/viewer/model.test.mjs`, `pathfinder/viewer/app.test.mjs`: five
  model checks, a CLI parity check, and eight browser checks.

## Checks completed for E

All green as of this handover:

```sh
cargo test --workspace --locked --offline --manifest-path pathfinder/Cargo.toml
PF_BROWSER=/usr/bin/chromium node --test --test-reporter=spec \
  pathfinder/viewer/model.test.mjs pathfinder/viewer/app.test.mjs
```

83 viewer checks (41 model, 42 browser) and the whole Rust workspace pass.
`git diff --check` is clean. `out/viewer-bom.png` is the review artifact, written
by the browser suite. Light, dark and narrow renderings were inspected by hand.

Parity is asserted directly: `pf bom` and `PFBom.snapshot()` are run over the
BOM, harness, placements and branched-harness graphs and must agree on every
assembly, part group, quantity, instance list and total length.

## Decisions made in E, worth knowing before F

- **Only recorded `Part` instances are counted, once each.** Nothing is invented
  for an assembly without a part number, and an assembly *with* one is counted
  as that part and still has its contents counted. That matches `pf bom` today;
  a purchased-assembly-versus-exploded policy would need an authored declaration
  and is documented as deferred in `examples/bom-review/README.md`.
- **Domain relevance is per instance, before grouping**, derived from ports, the
  conductors an instance owns, and what it contains. An instance no evidence
  classifies stays visible under every filter, both domains off included. A row
  can therefore be labelled both Electrical and Unclassified, and its quantity
  changes with the filter while the scope total does not.
- **A group's identity is `(scope, owning assembly, full part metadata)`.**
  Re-specifying a part moves its instances to a different group rather than
  renaming one in place; the emptied group keeps its previous membership and
  says so. `examples/bom-review` has a build variant for exactly this.
- **A row is not a contact.** Selecting one changes neither scope, view, nor the
  followed potential. Only the explicit Locate action navigates, and it returns
  to whichever drawing was last read.

## Next work — stage F, scoped Validation

The plan's section 9 is the contract. In outline:

1. Structured finding subject/coverage metadata in the Rust review engines, so
   scope resolution stops depending on `findingOwner()`'s string splitting.
   `model.js` already has `findings()` and `verdict()`; the plan's pitfall list
   (section 3, items 7 and 8) names both the ID parsing and the verdict helper
   that treats an all-not-applicable set as a pass.
2. A `validation.js` table module alongside `bom.js`. The shell contract it
   needs already exists: `ctx.reportState`, `ctx.updateReport`, the `#report`
   host, the hidden-drawing-controls path in `renderCanvas()`, and the
   `#bom-choice` button pattern in `renderViewChoice()`. Adding a second report
   destination should mostly be following those seams — but note `VIEWS` filters
   `name !== "bom"` when rendering the drawing pair, which wants generalising to
   "not a report" rather than a second special case.
3. Full-scope verdict visible regardless of table filters; distinguish failed,
   insufficient, passed, not-applicable, and no-recorded-coverage.
4. Cross-boundary relevance (a check between two assemblies shows in both,
   counted once in their common ancestor), current/previous comparison, and
   stale-build reporting in watch mode.
5. Share presentation with the inspector's existing finding cards.

Then stage G: migration cleanup, `visual-review.mjs` still uses the component
gallery and has not been pointed at view/domain controls.

## Environment and cautions

- Repo: `/home/viktor/dev/main/etee`. Chromium is `/usr/bin/chromium`.
- **Rebuild `pf-cli` after any JS/HTML edit.** Browser tests build exported HTML
  with the existing binary, which embeds viewer assets at Rust compile time.
  `touch pathfinder/crates/pf-cli/src/lib.rs` first; an `include_str!` change
  alone does not always retrigger the build.
- Browser tests need sandbox escalation for CLI subprocesses and Chromium; the
  Rust watch-server tests need local server access.
- `node --test` output inside the sandbox can conceal failure details. Use
  `--test-reporter=spec`, and `--test-name-pattern` to run a subset.
- A string `--config` value must be valid JSON, so it needs its own quotes:
  `--config 'CAB-1/W-1.spec="0.75 mm2 copper"'`. Nested module configs are
  addressed by their path relative to the root instance.
- `.claude/` is unrelated pre-existing untracked user data. Leave it untouched.
- Do not spawn subagents unless explicitly authorized by the user/instructions.
