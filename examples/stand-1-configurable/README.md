# STAND-1 — configurable variant

The parameterized variant of [the explicit stand](../stand-1/README.md), using the v0 language implemented in
`pathfinder/`. Build from the repository root:

```sh
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1-configurable/plant.star -o out/stand-1-configurable
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1-configurable/plant.star --config n_probes=2 --against out/stand-1-configurable/design.json -o out/stand-1-configurable-two
```

Open `out/stand-1-configurable/index.html`. Enter CAB-1 and click the card's `1`
port, then return to the plant: every object carrying that potential is
recoloured. It is one node of 16 ports reaching `plant/TT-101:1` through the
probe cable, junction-box terminal, harness cable, crimped lead end, harness
connector, cabinet connector, and cabinet terminal. Clicking any wire in any
drawing follows its potential the same way. Open `out/stand-1-configurable-two/index.html` and select **Hide unchanged**
to see the additional hardware. The default has one Pt100 probe and four short
field cables: W101 (temperature), W102 (pressure), W103 (fill valve), and W104
(vent valve). Increasing `n_probes` adds TT-102, W105, two terminals in each
strip, two harness lead ends, another tank well, and RTD card pins `3` and
`4`. Values from
1 to 8 are supported. Existing probe nodes retain their IDs and membership.
The configurable connector and RTD card are generic parts, not fixed-capacity
manufacturer products.

The P&ID is GN2 supply → hand valve → regulator → fill valve → tank → vent
valve → vent boundary. Tubes declare unconditional continuity; valve,
regulator, and tank ports remain separate. Pressure and temperature sensors
connect to tank process ports. No flow simulation or control behaviour is
implied by these connections.

Probes and the pressure transmitter are components with a process side and a
signal side, drawn as one grouped symbol each; neither is wrapped in a module.
`cabinet.star`, `junction.star`, and `harness.star` own their assemblies.
`@hardware/TerminalStrip.star` is a terminal strip: one spring terminal per circuit, joining the
wire that arrives and the wire that leaves at one potential under two names.
`@hardware/LeadEnds.star` crimps one ferrule onto each core, so the harness ends in visible
lead ends rather than stopping at the sheet edge; it declares `View(draw =
"box")` so those terminations read as a place. The cabinet takes the harness on
connector X10 and lands it on strip X1; the junction box has no plug, so the
harness arrives as lead ends on strip X2.
`lib/interfaces.star` defines shared nominal types and a contact allocation
that grows with the probe count. Generic standard connectors and cables
supply contacts and cores. Frame and enclosures are Components with Parts so
the BOM counts them. Generic cable modules retain unused optional shield
nets, which appear as isolated nodes in exports.

See [the Pathfinder README](../../pathfinder/README.md) for `check`, `netlist`,
`bom`, `watch`, configuration syntax, and the implemented language subset.

The cabinet also exposes `n_terminals`: `--config n_probes=2 --config
CAB-1.n_terminals=8` reports the shortage at the cabinet source location.
`CAB-1.n_terminals=12` supplies the ten allocated and two spare terminals.

## Physical assignments

The example now assigns strip positions, connector contacts, cable cores, and
card pins explicitly. These are design assignments for generic hardware, not a
verified manufacturer pinout. Strip positions and core IDs must be marked on
the built assemblies; `a`/`b` distinguish the two terminal clamp sides, and
`face`/`back` distinguish a connector contact's mating and termination sides.
Select real products and map their actual markings before releasing assembly
instructions. Connector orientation, product compatibility, and individual
cabinet wire lengths are still unspecified.

`lib/interfaces.star:field_allocation()` declares the default allocation:

| Circuit | Strip position / connector contact / harness core |
| --- | --- |
| `loop_p`, `loop_n` | `1`, `2` |
| `fill_out`, `fill_ret` | `3`, `4` |
| `vent_out`, `vent_ret` | `5`, `6` |
| `rtd1_p`, `rtd1_n` | `7`, `8` |
| Additional probe pairs | `9`/`10`, then subsequent pairs |

The example uses the same numbers along the harness route, but the assignments
are independent: cabinet `positions` and `pinout`, junction-box `positions`,
and harness `pinout` and `core_map` can differ. Both mating connector halves
must assign each circuit to the same contact. The generic RTD card uses pins
`1`/`2` for the first probe, `3`/`4` for the second; the digital output card
uses `1`/`2` for fill and `3`/`4` for vent. Short field cables use cores `1`/`2`.
Cable colours are assigned by core ID, so circuit field order does not define
which colour a numbered core has. Colours repeat on larger harnesses; core
numbers provide the unique identification.

In the cabinet drawing, `3:a` identifies terminal position 3,
clamp a. `X:back.3` identifies the actual
connector component X, contact 3, on its termination side. Logical interface
names remain in technical details. Net names label the wires; symbols show
only their pin designations. The inspector lists every component, pin, and net
in a linked table grouped by component, including descendant pins when selecting
a module. Each component is named once; selecting a component directly shows
only Pin and Net columns.

Export the direct electrical connections and conductor details:

```sh
pathfinder/target/debug/pf connections out/stand-1-configurable/design.json > out/stand-1-configurable/connections.json
```

Each connection lists its actual component pins. Cable records include core
ID, circuit, colour, gauge, and length. This report describes connections,
including connector mating, rather than declaring a separate wire for every
row. Nets with more than two endpoints are flagged `junction_requires_routing`;
the graph does not specify their wire routing order. Unconnected nets remain
visible. This is a connection schedule, not a complete manufacturing cut list.


Hardware definitions now live in [the shared catalogue](../../libraries/hardware/README.md).
The stand imports them through `@hardware/...`; its files describe placement,
configuration, and connectivity. The repository `pathfinder.json` supplies the
shared library mapping. Harness construction features have their own
[focused example](../harnessing/README.md) to keep this stand readable.
