# Shared hardware library

Both `examples/stand-1` and `examples/harnessing` import these definitions through
`@hardware/...`. The repository's `pathfinder.json` maps that name to this directory.
Another project can map `hardware` to the same checkout or a vendored copy;
imports are local and no package is downloaded automatically.

| File | Responsibility |
| --- | --- |
| `interfaces.star` | Shared signal bundles, independent of pin numbers |
| `electrical.star` | Terminals, ferrules, cards, splices, earth studs, sleeves |
| `process.star` | Valves, instruments, vessel variants, and tubes |
| `mechanical.star` | Enclosures and frames |
| `cables.star` | Cable catalogue and assembly adapters |
| `TerminalStrip.star`, `LeadEnds.star` | Reusable assemblies of physical components |

`ComponentType` declares a leaf's pins, common metadata, attribute schema,
and fixed continuity. Instantiation supplies its name, connections, and values
for declared attributes. `Module` remains the reusable assembly mechanism.
Parametric types such as `rtd_input(channels)` define a family in this library;
a system sheet selects a variant rather than inventing a device inline.

Most entries are explicitly generic design specifications carried over from the
stand example. Centralizing them does not turn them into orderable vendor parts.
They still need product selection or fabrication drawings and tolerances. The
supply and vent types are system boundaries, not purchased BOM items.

`Belden9842` is a product-backed example. Its two pairs, stripe colours, 24 AWG
cores, overall foil/braid shield, drain, and PVC jacket come from the
[manufacturer's datasheet](https://catalog.belden.com/techdata/EN/9842_techdata.pdf).
Numbers 1–4 are assembly core identifiers; the actual product uses stripe colours.
Shield and drain ends are separate accessible ports on one continuous screen
potential. Connector selection and termination details remain assembly decisions.

Do not put supplier pinouts or new physical attributes into instance calls.
Add or revise the type here, including its schema and reference documentation,
then reuse it from the project. New names in a typed instance call are rejected.
