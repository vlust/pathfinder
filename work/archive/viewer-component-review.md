# Component visual review

Archived 2026-09-14: completed visual correction report from 2026-09-07.
Capture counts, test totals and generated artifacts below are historical, not a
fresh verification run. Remaining viewer candidates are in the
[decision inventory](../README.md).

Reviewed 2026-09-07 after the first symbol-library preview. The review covers
all 67 instances in the default stand, including folded connections and every
nested drawing, and repeats the drawing audit with eight probes (137 instances).
The capture run visited 19 default drawings and 47 eight-probe drawings, producing
106 and 239 component presentations respectively. Mixed modules were captured
in overview, fluidic, and electrical lenses; single-domain modules use their
default context. Repeated terminals, ferrules, and probes are included.

## Findings and fixes

| Objects reviewed | Findings and resulting behavior |
| --- | --- |
| `FV-201`, `VV-202` | Retained independent valve/coil drawings. Centered the two symbols within a more visible shared frame. Reserved layout space for full captions and highlighted-port counts. Single-domain drawings remain independent. |
| `TK-100` | Top connection competed with the centered caption; thermowell labels touched the vessel outline. Moved captions away from top anchors and widened the thermowell label area. Checked all eleven connections with eight probes. |
| `PT-101`, the `TT` probe components | Mixed-domain fallback boxes were oversized and labels crossed their outlines. Reduced fallback bodies and reserved enough space between contacts and the inner boxes for their labels. |
| `TT-101` through `TT-108` wrappers | The authored purpose was cut off. Box purposes now wrap; symbol captions reserve room for purpose text too. |
| Cabinet and harness connectors (`X10`, `X1`, and their `X` components) | Labels crowded a notched outline, many contacts looked disconnected, and contact ordering introduced avoidable crossings. Replaced the outline with separated through-contact rows, increased label space, and matched canonical field order. Gender remains stated in the purpose; contact marks distinguish filled/open presentations. Following one contact no longer recolors every circuit. |
| Terminal strips `X1`, `X2`, and their spring terminals | Both sides could face the same direction and matching contacts had different row order. Real through-segments now establish opposite sides; sorted contacts align rows. Individual terminal symbols retain their own captions and contacts. |
| `E1` lead ends and all ferrules | The group had both sets of contacts on one side, while individual ferrules occupied large blank boxes. Split the sides and added a compact crimp-sleeve symbol to each ferrule. |
| `W1`, `W101`–`W104` and their cable components | Opening a cable folded both ends back to the same side and hid its internal conductors. Ends now sit on opposite sides; actual component-owned segments are visible and clickable inside the cable. Extra header spacing keeps the first wire label clear of the type label. |
| `A_AI`, `A_DO`, `A_RTD` | Applied consistent contact ordering, partner-facing contacts, and content-sized boxes. Checked all sixteen RTD terminals with eight probes. |
| `CAB-1`, `JB-1`, `W-FIELD-1` | Retained product bundling and physical identity. Improved socket placement using the real through-connections. |
| `GN2-SUPPLY`, `HV-001`, `PR-100`, `VENT`, `FRAME`, both enclosures | Checked labels and connections under each applicable lens. Applied compact box sizing; equipment without attached art keeps its labelled representation. |
| `L-001`–`L-006` and other folded connections | Checked sheet routing and labels. Layout edge direction now respects fixed anchors and through-connection sides, without declaring physical flow or changing connectivity. |
| Every parent boundary | Removed empty boxes after domain filtering. Opening a module no longer selects all its boundaries. Clicking a boundary selects that box alone; highlighting and counts only reflect its own fields. |
| All symbol captions | Full purpose text is retained, captions and highlight counts have reserved layout space, and clicking a caption selects the object. Double-clicking a module caption opens its drawing. |

## Artifacts and reproduction

- [Default viewer](../../out/stand-1/index.html)
- [Default component gallery and complete drawings](../../out/component-review/index.html)
- [Eight-probe viewer](../../out/stand-1-eight/index.html)
- [Eight-probe gallery and drawings](../../out/component-review-eight/index.html)
- [Two-probe comparison](../../out/stand-1-two/index.html)

These are generated artifacts. Rebuild the viewer, then capture it from the
repository root with:

```sh
node pathfinder/viewer/visual-review.mjs out/stand-1 out/component-review
```

The script uses the existing Playwright installation, opens each module through
the viewer controls, and writes native-size component galleries, complete SVG
and PNG drawings, and an inventory with rendering errors. It captures real
viewer output, rather than maintaining a separate symbol renderer.

## Validation and remaining scope

All workspace Rust tests, 18 model tests, and 10 Chromium acceptance tests pass.
New checks cover boundary filtering/selection/highlighting, opposite cable ends,
internal-wire clicks, independent connector contact highlights, clickable
captions, dense component-label overlap, and connection endpoints reaching real
contacts. Both complete capture runs reported zero rendering errors. Reviewed
light/dark connector highlighting and grouped symbols, both pure-domain valve
representations, and the eight-probe tank/connector/terminal variants.

The reviewed golden-graph change contains presentation data only: twelve
changed or added symbol attachments, updated connector/tank geometry, and the
new ferrule definition. Ports, nets, segments, and nodes are unchanged.

This is a visual correction pass on the existing renderer. Equipment without
attached art still uses labelled boxes; specialized notation and manual layout
remain separate work in the experience plan. Large sheets still benefit from
zooming and panning instead of reading every label at whole-sheet Fit.
