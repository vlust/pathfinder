# Reviewing scoped Validation

> **Status under kernel v2.** Checks are a separate, optional layer that is
> built after the kernel ([checks](../../docs/v2/checks.md)). No check engine
> is present yet, so these sheets build and their Validation view reports no
> recorded coverage: the mating and contact findings in the table below are
> what the manufacturing check will report when it exists. The pair itself is
> derived from the wiring, with no `mate()` call. The viewer's own tests
> exercise this view by handing it findings in the shape an engine writes.

Build from the repository root, then open the [viewer](../../out/validation-review/index.html)
and choose **Validation**:

```sh
cargo build --locked --offline --manifest-path pathfinder/Cargo.toml -p pf-cli
pathfinder/target/debug/pf build examples/validation-review/plant.star -o out/validation-review
pathfinder/target/debug/pf build examples/validation-review/plant.star --config wrong_key=false --against out/validation-review/design.json -o out/validation-review-fixed
pathfinder/target/debug/pf build examples/validation-review/plant.star --config include_pair=false --against out/validation-review/design.json -o out/validation-review-removed
```

The connector family is `demo-4`, an invented specification used to exercise
checks. This example does not select hardware for procurement or manufacture.

| Exercise | Expected result |
| --- | --- |
| Read the root summary. | 1 failed, 0 insufficient, 1 passed, 11 not applicable. The mating mismatch between A and B appears once. |
| Open A, then B. | The same mating finding is visible in both scopes, with the other cabinet identified as external context. |
| Open A/UNRELATED or UNCHECKED. | No recorded coverage. An assembly-level subject does not imply its unrelated children were checked. |
| Open UNUSED. | All four contact checks are not applicable. This is distinct from a passed scope. |
| Filter to Pass and disable Electrical. | Rows disappear, but the full-scope failed verdict remains. Reveal unresolved checks restores the filters needed to see the mismatch. |
| Select the mating row. | The inspector shows evidence, typed subjects and source. Scope and the followed electrical potential stay unchanged. Locate/Open are explicit navigation actions. |
| Change sort/filter settings, switch to BOM and back. | Each report retains its own state; drawing pan/zoom is separate. |
| Export JSON. | Exported findings match the displayed rows, alongside full-scope verdicts, diagnostics and build freshness. |
| Open the [fixed comparison](../../out/validation-review-fixed/index.html). | The current recorded applicable checks pass; the previous verdict remains failed. The mating check is Resolved. Locate on its previous evidence shows the previous hardware snapshot. |
| Open the [removed comparison](../../out/validation-review-removed/index.html). | The current checks are all not applicable. Old mating/contact results say No longer recorded; removal does not establish that the problem passed a check. Removed hardware remains locatable. |

For missing routing information, use the [harness showcase](../harnessing/README.md):
MATED-PAIR includes unresolved contacts and wires without a layout. SPLIT-HARNESS
includes authored route checks. Validation presents the existing Rust rules;
it does not add a browser implementation of them.

To review live freshness, run:

```sh
pathfinder/target/debug/pf watch examples/validation-review/plant.star -o out/validation-review
```

Open the printed HTTP URL. Introduce a temporary syntax error in a source file
and save: the old graph remains visible with a build-failure banner, and the
Validation summary identifies its results as the last good build. Repair the
source and save: freshness recovers without changing the selected report's sort
or filters. Offline HTML represents its exported snapshot and performs no polling.

The browser suite generates `out/viewer-validation-{light,dark,narrow,stale}.png`.
To capture every module's four destinations in both themes:

```sh
PF_BROWSER=/usr/bin/chromium node pathfinder/viewer/visual-review.mjs out/validation-review out/validation-review-gallery
```

Open the [capture gallery](../../out/validation-review-gallery/index.html).
Its inventory contains the scope, view, theme and provider for every capture.
