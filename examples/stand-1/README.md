# STAND-1

The runnable GN2 pressurisation stand, using the v0 language implemented in
`pathfinder/`. Build from the repository root:

```sh
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star -o out/stand-1
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star --config n_probes=2 --against out/stand-1/design.json -o out/stand-1-two
```

Open `out/stand-1/index.html`. Enter CAB-1 and click the card's `ch1.p`
port, then return to the plant: every object carrying that potential is
recoloured. It is one node of 16 ports reaching `plant/TT-101:1` through the
probe cable, junction-box terminal, harness cable, crimped lead end, harness
connector, cabinet connector, and cabinet terminal. Clicking any wire in any
drawing follows its potential the same way. Open `out/stand-1-two/index.html` and select **Hide unchanged**
to see the additional hardware. The default has one Pt100 probe and four short
field cables: W101 (temperature), W102 (pressure), W103 (fill valve), and W104
(vent valve). Increasing `n_probes` adds TT-102, W105, two terminals in each
strip, two harness lead ends, another tank well, and RTD card pins `ch2.p` and
`ch2.n`. Values from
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
`strip.star` is a terminal strip: one spring terminal per circuit, joining the
wire that arrives and the wire that leaves at one potential under two names.
`leads.star` crimps one ferrule onto each core, so the harness ends in visible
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
