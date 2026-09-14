# Harness feature coverage against WireViz

Local audit 2026-09-14: this is a dated comparison and backlog input; upstream
WireViz has not been re-reviewed. Pathfinder now has `din47100(1..44)` in
`pathfinder/std/colours.star` and scoped BOM CSV export in `pathfinder/viewer/bom.js`.
The old palette row and export summary below predate those changes. Broader
schemes, gauge conversion, image assets, integrated drawing/print exports and
manufacturing records remain candidates in the [decision inventory](README.md).

Reviewed 2026-09-07 against WireViz's published
[feature overview](https://github.com/wireviz/WireViz),
[syntax](https://github.com/wireviz/WireViz/blob/master/docs/syntax.md), and
[tutorial](https://github.com/wireviz/WireViz/blob/master/tutorial/readme.md).
This is a functional comparison, not YAML input compatibility or a claim of
complete parity. Pathfinder retains system-wide connectivity; WireViz focuses
on documenting individual cables and harnesses.

| Capability | Pathfinder now | Demonstration / remaining work |
| --- | --- | --- |
| Reusable connector/cable definitions | Supported | Shared imports, ComponentType, CableType, Module |
| Numbered contacts and signal labels | Supported | Stand pin allocation and grouped inspector table |
| Nonsequential pin assignment | Supported | DATA-LINK swaps far pins 3/4 |
| Cable and independent-wire construction | Supported | DATA-LINK / POWER-BREAKOUT |
| Per-wire colours, including stripes | Rendered in Electrical | Ordered base/stripe colours; contrast outlines and colour-preserving tracing; System overview retains domain colours |
| Named colour-code palettes | Partial | Existing small fixture palette; full DIN/IEC/TEL/T568 schemes still missing |
| mm² and AWG gauge values | Supported | Both appear in the harness showcase |
| Gauge-equivalence conversion | Missing | No automatic AWG/mm² conversion |
| Shield connections | Supported | Explicit screen and drain ports, single-ended external termination |
| Loops and daisy chains | Supported topology | Black loopback; splice and wire chains |
| Ferrules and multiwire splices | Supported topology | Shared ferrule and three-entry splice types |
| Unconnected contacts and components | Supported | Spare contacts remain inspectable |
| Extra BOM hardware | Supported as instances | Sleeve, ferrules, earth stud; no quantity-multiplier shorthand |
| BOM counts and material lengths | Supported | Counts retained; total mm length and per-instance cutlist added |
| Product and supplier metadata | Supported | Part metadata and common clickable datasheet field |
| Rendered notes | Supported | Class documentation and per-instance purpose |
| Embedded product images | Missing | Vector symbols exist; raster product photos are not implemented |
| Print/export pipeline | Partial | Offline interactive HTML and existing SVG capture utility; no integrated PNG/SVG/PDF/TSV export suite |
| Harness layout drawing | Partial | Authored 2D route model with breakouts, envelopes, and route-aware tracing; no interactive editing or automatic placement |
| Layout/style customization | Partial | Lenses, symbols and drawing hints; no GraphViz tweak API or print templates |
| YAML ranges and automatic anonymous items | Different authoring | Starlark comprehensions and explicit stable names |

The comparison of syntax features above follows the published
[WireViz syntax reference](https://github.com/wireviz/WireViz/blob/master/docs/syntax.md).
The omitted presentation/export facilities remain a real gap even where graph
connectivity is already expressive enough.

## Additional construction semantics

Explicit pair membership and multiple screen groups are now modelled as cable
type data. I did not find a twist-group field in WireViz's current
[Cable dataclass](https://github.com/wireviz/WireViz/blob/master/src/wireviz/DataClasses.py)
or its syntax reference; this is an inference from the public implementation,
not a claim about every fork or future release. Pair membership never creates
electrical continuity. Screen, drain, and their bond do create explicit segments.

The old generic `Cable.star` boolean `twisted` is legacy descriptive metadata;
it does not identify a pair. Use `CableType(pairs=...)` for buildable pair
assignments. Its shield option now also exposes physical `A.S`/`B.S` ports.

## Remaining engineering gaps

The generic catalogue still needs actual products or complete fabrication
specifications. Product mating compatibility is now checked against authored
mating-interface and contact records, and route membership, continuity, and cut
length against an authored layout; each reports pass, fail, insufficient
information, or not applicable. Electrical ratings, bend radii, strip lengths,
crimp/tool selection, tolerance/allowance rules, and test procedures are not
validated. Net fan-outs without explicit splice/wire topology remain flagged
rather than silently routed.

ComponentType supplies declared types, defaults, required values, allowed values,
fixed pins, documentation, and fixed continuity. It is a callable Starlark type
factory rather than a Python class system: inheritance, arbitrary methods, and
nested attribute schemas are not implemented. The low-level Component/Part
primitives remain available to library authors and for backward compatibility.
Schema enforcement happens during Starlark instantiation; arbitrary saved JSON
metadata is not independently revalidated against a registered type catalogue.

The next steps toward parity are print/export artifacts, complete colour palettes
and gauge conversion, product imagery, and manufacturing-specific termination
records. Keep each addition in the standard library or shared catalogue and
exercise it in a focused harness example, rather than expanding the process stand.
