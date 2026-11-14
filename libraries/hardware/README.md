# Shared hardware library

Both `examples/stand-1` and `examples/harnessing` import these definitions through
`@hardware/...`. The repository's `pathfinder.json` maps that name to this directory.
Another project can map `hardware` to the same checkout or a vendored copy;
imports are local and no package is downloaded automatically.

| File | Responsibility |
| --- | --- |
| `interfaces.star` | Shared signal bundles, independent of pin numbers |
| `beckhoff.star` | Beckhoff EtherCAT Terminals, with the manufacturer's terminal point maps |
| `wago.star` | WAGO TOPJOB S rail-mounted terminal blocks and a jumper bar |
| `electrical.star` | Terminals, ferrules, cards, splices, earth studs, sleeves, test connectors |
| `process.star` | Valves, instruments, vessel variants, and tubes |
| `mechanical.star` | Enclosures and frames |
| `cables.star` | Cable catalogue and assembly adapters |
| `phoenix.star`, `Phoenix4.star` | Phoenix Contact: COMBICON cable/cable connectors and their allocation adapter; PT push-in terminal blocks, FBS bridges and the PT 4-HESI fuse block; the PLC-RSC relay module; the QUINT4 power supply; and, as part records a cabinet layout names, the NS 35 rail, CD wiring duct, CLIPFIX end bracket and D-ST end cover |
| `showcase-cables.star` | Generic four-core actuator cable specification |
| `connectors.star` | A demonstration connector family with mating and contact records |
| `TerminalStrip.star` | A reusable assembly of physical components |
| `ferrules.star` | Generic DIN 46228-4 ferrules and twin ferrules, and the `FERRULES` catalogue a wiring policy chooses from |

`ComponentType` declares a leaf's pins, common metadata, attribute schema,
and fixed continuity. Instantiation supplies its name, connections, and values
for declared attributes. `Module` remains the reusable assembly mechanism.
Parametric types such as `rtd_input(channels)` define a family in this library;
a system sheet selects a variant rather than inventing a device inline.

Named pin parameters keep connections readable: `Pt100Probe("TT-101", p =
temperature.p, n = temperature.n)` uses the type's `Pin("1", Net)` and
`Pin("2", Net)` declarations. Connector handles such as `x1.p1` retain physical
marking `1`, and `RedWire("W1", a = x1.p1, b = x2.p1, length = mm(250))` retains
cable ends `A.1` and `B.1`. Physical pin maps remain supported for configurable
assemblies. Reports and geometry always use the original physical markings.

## Sourced products

`beckhoff.star` and `wago.star` are the entries that name a product. Everything
in them is quoted from the manufacturer's own documentation, and the page it
came from is in a comment above the type and in its `datasheet` link.

A Beckhoff terminal's pins are the terminal points printed on its housing,
numbered 1 to 4 down the left column and 5 to 8 down the right. What each point
carries does not follow that order — the EL1008 puts input 2 on point 5, and
the EL3204 puts channel 2 on points 5 and 6 — so the pin parameters name the
channel and the physical marking stays what the housing says. The three power
contacts that run through a terminal block are pins as well, on the terminals
that use them: a sensor supply crossing the block is a connection, and a design
that never says where a load returns has not said how it is wired. The EL3204
declares none, because it runs from the E-bus and takes nothing from them.

Deliberately absent from the coupler: its two RJ45 ports. An EtherCAT port is
eight conductors and a screen rather than one potential, and nothing here
states their pinout, so the coupler records only the potentials that leave it
on wire. The E-bus behind the terminals is internal to the block and is not a
wired connection either.

A WAGO TOPJOB S block is one potential with several clamping points on it, and
that is what these types declare — with one exception. `2002-1611` is a fuse
block and its two points are separate, because a pivoting fuse holder is not a
connection a drawing may assume. `2002-405` is the five-way jumper bar: it is
hardware in the cabinet and a connection in the drawing at once, so a strip
whose blocks are commoned has the part that commons them in its parts list.

Colour is part of the item number in that family rather than an attribute of
one type — `2002-1201` is grey, `2002-1204` blue, `2002-1207` green-yellow —
and it carries no electrical meaning. What a colour is used for is a convention
a drawing states.

`examples/cabinet-io` wires both families to four field circuits.

`phoenix.star` is sourced the same way, from phoenixcontact.com on 14 Nov
2026, and so are the dimensions every rail-mounted type now states: `width`
along the rail, `height` on the panel and `depth` off it, as the page gives
them. A value a page does not state is left out and said so, never filled
in; the EL9011 states no height. A rail's and a duct's `width` is across its
run, as the catalogue gives it.

Mounting hardware has no connectivity, so it is not a type: `NS_35_7_5_PERF`,
`CD_40X60_CUS`, `CLIPFIX_35` and `D_ST_2_5` are part records, like the
ferrules, and a cabinet's layout file names them where it places them.
`examples/relay-cabinet` uses all of them.

## Generic specifications

Most other entries are explicitly generic design specifications carried over
from the stand example. Centralizing them does not turn them into orderable vendor parts.
They still need product selection or fabrication drawings and tolerances. The
supply and vent types are system boundaries, not purchased BOM items.

`Belden9842` is a product-backed example. Its two pairs, stripe colours, 24 AWG
cores, overall foil/braid shield, drain, and PVC jacket come from the
[manufacturer's datasheet](https://catalog.belden.com/techdata/EN/9842_techdata.pdf).
Numbers 1–4 are assembly core identifiers; the actual product uses stripe colours.
Shield and drain ends are separate accessible ports on one continuous screen
potential. Connector selection and termination details remain assembly decisions.

`test_connector(contacts, columns)` carries two physical views: a mating face
and a wire-entry face, generated by `connector_faces()` as mirror images of one
contact grid. They demonstrate how the two sides of a connector relate, and the
inspector will follow one contact through both and into the schematic. The
layout is an authored grid on a nominal pitch, and each view says so in its
`source`: it states no real cavity dimensions and is not a product drawing. A
sourced connector family with reviewed drawings is a separate decision.

`connectors.star` holds `demo-4`, a family invented for this repository. Its
dimensions, accepted wire sizes, and insulation range are plausible round
numbers rather than a product's; what is real is the shape of the records and
what the checks conclude from them. Replace it with a sourced family and its
reviewed drawings before anything here is used to buy or build hardware.

Do not put supplier pinouts or new physical attributes into instance calls.
Add or revise the type here, including its schema and reference documentation,
then reuse it from the project. New names in a typed instance call are rejected.

The [integrated stand showcase](../../examples/stand-showcase/README.md) combines
these cabinet products with Phoenix Contact connectors and a routed field harness.
