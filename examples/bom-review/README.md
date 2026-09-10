# Reviewing the scoped bill of materials

Open the [showcase](../../out/bom-review/index.html) and choose **BOM**. It sits
next to Connectivity and Assembly rather than inside them: exactly one view is
active, and the BOM never claims to be a drawing. **Return to Connectivity** —
or **Return to Assembly**, whichever drawing you last read — goes back.

The example is a small skid: a frame, one cabinet holding a dual-domain valve,
a flow sensor, a bolt and repeated connectors, and a harness inside that cabinet
holding two cuts of the same wire stock and a heat-shrink sleeve. `NO-PART` is a
component nobody gave a part number to.

| Where | Try | Expected result |
| --- | --- | --- |
| plant | Read the summary and the section headings. | 9 of 9 recorded part instances in 7 rows, grouped under `.`, `CAB-1` and `CAB-1/W-1`. The root rolls up everything nested inside it. |
| plant | Find the **bulk-wire** row. | Quantity 2, and `200 mm known; 1 unrecorded` rather than a total. One cut was measured and the other was not, so there is no total to report. |
| plant | Turn **Fluidic** off, then **Electrical**, then restore both. | The rows narrow; the summary keeps saying `of 9`. The valve appears once under either domain. With both off only the frame, the bolt and the sleeve remain — unclassified material is still material. |
| plant | Select the **generic-4-contact-connector** row. | The inspector opens its two constituents. The scope, the view and any potential you were following are all unchanged: a row is not a contact. |
| plant | In the inspector, click **CAB-1/X2**, then **Locate** on it. | Clicking the name inspects it without leaving the table. Only Locate moves you, and it opens the drawing you last read. |
| plant | Sort by **Quantity**, press **Descending**, collapse `CAB-1`, scroll, switch to a drawing and back. | The sort, the collapsed section and the scroll position are all still there. The drawing keeps its own pan and zoom; they never share a viewport. |
| plant | **Export CSV**. | The exported rows are the rows on screen, in the order on screen, with quantities, both length columns, the domains, and the source instance paths. |
| CAB-1 / W-1 | Open the harness. | 3 of 3 parts, under a single `.` section. Entering a scope changes the object under study, never the question being asked. |
| CAB-1 / BOLT | Open the leaf. | A component answers with its own part, listed under the assembly it is installed in. A leaf never becomes an empty view. |
| NO-PART | Open it. | "No parts recorded in this scope." The BOM stays selected; an empty scope is an answer, not a reason to switch views. |

Also try dark appearance and a narrow window. The table scrolls in its own
region and the toolbar wraps. All generated HTML is self-contained and opens
offline.

## Comparisons

The [added variant](../../out/bom-review-added/index.html) builds the cabinet
with three connectors against the default two; the
[removed variant](../../out/bom-review-removed/index.html) builds it with one;
the [re-specified variant](../../out/bom-review-respec/index.html) keeps every
instance and changes only the wire stock's specification. All three compare
against the default design, so review needs no hand-edited JSON.

Open either in BOM. Each row reports the current build and the previous build
separately, with a quantity delta. In the removed variant the connector row
reads 1 current against 2 previous, and its constituent list marks `CAB-1/X2`
as previous only. `W1` is cut to a different length in each variant, so the wire
row's known subtotal moves — 300 mm added, 100 mm removed — while its total
stays unknown and no length delta is invented against an unknown total.
**Hide unchanged** narrows the table to the rows that actually differ and says
so; the summary still describes the whole scope.

The re-specified variant is the case where hardware stays put and its identity
moves. The same nine parts occupy eight rows: the old `0.5 mm2 copper` group
drops to 0 current against 2 previous, and a new `0.75 mm2 copper` group holds
the same two cuts. Select the emptied group. It lists `W1` and `W2` as previous
only, reports no current length for them — that belongs to the group they moved
to — and says that inspecting one opens the specification it has now. Locate
still takes you to the cut itself. Nothing is renamed in place: a different part
is a different part, and each group speaks only for the snapshot it is in.

## What is counted, and what is not

- Only instances that carry a `Part` record are counted, once each. Ports,
  nets, endpoint proxies and logical bundles are not hardware and add nothing.
- A twelve-core cable is one length of cable, not twelve. Compare
  `pf bom out/harnessing/design.json` with the viewer's SCHEME-CABLE scope.
- Full part metadata is the grouping key, so two generic specifications of the
  same kind stay separate rows. `pf bom` groups by exactly the same key, and the
  browser suite asserts the two agree on each of the example graphs.
- Scope is inclusive of the subtree. Each row is filed under the nearest
  enclosing assembly, which is how `pf bom` files it too.
- Domain relevance is decided per instance, from its ports, the conductors it
  owns and what it contains, before any grouping. It is never guessed from a
  name. An instance no evidence classifies is unclassified material and stays
  visible under every filter — including a cut of wire whose twin is wired,
  which is why the `bulk-wire` row is labelled both Electrical and Unclassified.
- Lengths are reported as recorded. A group with any unmeasured member has no
  total; it reports the known subtotal and how many members are unmeasured.
  Nothing is substituted for a missing length and no cut is inferred from a
  drawing.

### Purchased assemblies

An assembly that carries its own `Part` record is counted as that part, filed
under itself, and its contents are still counted as their own material. That is
what `pf bom` does today, and the viewer matches it rather than inventing a
second policy. A purchased-assembly BOM — one that reports the bought item and
suppresses the material inside it — would need an authored declaration saying
which it is, plus a viewer control to choose the cut. Neither exists yet, so
nothing here decides it silently: an assembly nobody gave a part number to is
never invented as a purchased item, and one that has a part number never loses
the material inside it.

## Rebuild the review files

Run from the repository root:

```sh
cargo build --locked --offline --manifest-path pathfinder/Cargo.toml -p pf-cli
pathfinder/target/debug/pf build examples/bom-review/plant.star -o out/bom-review
pathfinder/target/debug/pf build examples/bom-review/plant.star --config count=3 --against out/bom-review/design.json -o out/bom-review-added
pathfinder/target/debug/pf build examples/bom-review/plant.star --config count=1 --against out/bom-review/design.json -o out/bom-review-removed
pathfinder/target/debug/pf build examples/bom-review/plant.star --config 'CAB-1/W-1.spec="0.75 mm2 copper"' --against out/bom-review/design.json -o out/bom-review-respec
pathfinder/target/debug/pf bom out/bom-review/design.json
```

`out/viewer-bom.png` is captured by the browser acceptance suite. Rebuild
`pf-cli` after editing any viewer asset: the exported HTML embeds them at Rust
compile time.
