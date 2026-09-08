# Harness construction showcase

A small companion to the process stand. Hardware definitions live in
[`libraries/hardware`](../../libraries/hardware/README.md); the example sheets
only instantiate and connect them.

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/harnessing/plant.star -o out/harnessing
pathfinder/target/debug/pf connections out/harnessing/design.json > out/harnessing/connections.json
pathfinder/target/debug/pf cutlist out/harnessing/design.json > out/harnessing/cutlist.json
pathfinder/target/debug/pf bom out/harnessing/design.json > out/harnessing/bom.json
```

Open `out/harnessing/index.html` and enter one of the assemblies:

- **DATA-LINK:** Belden 9842, two explicit twisted pairs, stripe colours,
  24 AWG conductors, an overall foil/braid screen, and a bonded drain.
  The far connector swaps pins 3/4. Only the near drain is connected to an
  earth stud. Selecting W1 shows its datasheet, cut length, pairs, and screen.
- **POWER-BREAKOUT:** three red wire cuts feeding a three-entry splice,
  a black loopback between pins of one connector, unused contacts, and a
  separately counted heat-shrink sleeve. The red material totals 1200 mm;
  the cable in DATA-LINK is one 2500 mm cut, irrespective of core count.
- **MATED-PAIR:** two housings of an invented `demo-4` family, stated to mate
  and stated how their cavities correspond. Its four cavities demonstrate the
  four things a check can conclude: cavity 1 passes, cavity 2's wire is the
  wrong size and too thickly insulated, cavity 3's wire is an accepted size
  whose insulation diameter nobody recorded, and cavity 4's contact was never
  specified. X3 and X4 are the same family with the same contact count and
  opposite genders in different keys, and do not mate. Select MATED-PAIR to
  read the findings; `pf check` prints the same conclusions.
- **SCHEME-CABLE:** a twelve-core generic cable with no manufacturer and no
  stated construction, so it takes its core order from DIN 47100 and records
  the scheme it borrowed. Cores 1–10 are solid; 11 (grey/pink) and 12
  (red/blue) are the scheme's first striped rows. Contact numbering here is
  this sheet's own choice — a colour scheme never decides a pinout.

The cable definition is central:

```python
Belden9842 = CableType("hardware.Belden9842",
    cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24)),
             "3": Core("WHOG", awg(24)), "4": Core("OGWH", awg(24))},
    pairs = {"P1": ["1", "2"], "P2": ["3", "4"]},
    shields = {"S": {"cores": ["1", "2", "3", "4"],
        "layers": ["foil", "braid"], "drain": "D", "drain_gauge": awg(24)}},
    ...)
```

The assembly supplies `length=mm(2500)` and a `pins` dictionary. Signal cores
have `A.1`/`B.1` through `A.4`/`B.4`; the screen has `A.S`/`B.S`, and its drain
has `A.D`/`B.D`. Omitted pins exist as unconnected physical endpoints. Pair
membership adds construction information without joining the two conductors.
Multiple screens can identify different subsets of cores. A screen with a
drain declares their electrical bond; external earthing must still be wired.

The generic four-contact connectors and splice illustrate topology; their
manufacturer parts have not been selected. The example demonstrates connectivity
and construction records, not a completed RS-485 circuit or released harness.
Cut lengths have no inferred stripping, service-loop, or manufacturing allowance.

See the [WireViz comparison](../../docs/wireviz-coverage.md) for supported features
and the remaining gaps.
