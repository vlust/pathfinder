# STAND-1

An executable reduction of the GN2 pressurisation showcase, using the v0
language implemented in `pathfinder/`. Build from the repository root:

```sh
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star -o out/stand-1
cargo run --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star --config n_probes=2 -o out/stand-1-two
```

Open `out/stand-1/index.html`. The default has one Pt100 probe and four short
field cables: W101 (temperature), W102 (pressure), W103 (fill valve), and W104
(vent valve). Increasing `n_probes` adds TT-102, W105, two terminals in each
cabinet, another tank well, and RTD card pins `ch2.p` and `ch2.n`. Values from
1 to 8 are supported. Existing probe nodes retain their IDs and membership.
The configurable connector and RTD card are generic parts, not fixed-capacity
manufacturer products.

The P&ID is GN2 supply → hand valve → regulator → fill valve → tank → vent
valve → vent boundary. Tubes declare unconditional continuity; valve,
regulator, and tank ports remain separate. Pressure and temperature sensors
connect to tank process ports. No flow simulation or control behaviour is
implied by these connections.

`cabinet.star`, `junction.star`, and `harness.star` own their assemblies.
`lib/interfaces.star` defines shared nominal types and a contact allocation
that grows with the probe count. Generic standard connectors and cables
supply contacts and cores. Frame and enclosures are Components with Parts so
the BOM counts them. Generic cable modules retain unused optional shield
nets, which appear as isolated nodes in exports.

See [the Pathfinder README](../../pathfinder/README.md) for `check`, `netlist`,
`bom`, `watch`, configuration syntax, and the implemented language subset.
