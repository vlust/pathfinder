# Harness construction showcase

A small companion to the process stand. Hardware definitions live in
[`libraries/hardware`](../../libraries/hardware/README.md); the example sheets
only instantiate and connect them.

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/harnessing/plant.star -o out/harnessing
pathfinder/target/debug/pf connections out/harnessing/design.json > out/harnessing/connections.json
pathfinder/target/debug/pf cutlist out/harnessing/design.json > out/harnessing/cutlist.json
pathfinder/target/debug/pf bom out/harnessing/design.json > out/harnessing/bom.json
pathfinder/target/debug/pf check out/harnessing/design.json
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
  and stated how their cavities correspond. No `mate()` call says they are a
  pair: their faces sit on the same nets, and the pair is derived from that.
  Its four cavities are set up for the four things a contact check can
  conclude: cavity 1 fits, cavity 2's wire is the wrong size and too thickly
  insulated, cavity 3's wire is an accepted size whose insulation diameter
  nobody recorded, and cavity 4's contact was never specified. X3 and X4 are
  the same family with the same contact count and opposite genders in
  different keys; they are still a pair as wired. Whether a pair fits and a
  wire fits are findings of the manufacturing check, a separate and optional
  layer that is not built yet ([checks](../../docs/v2/checks.md)), so the
  design builds and `pf check` has nothing to say about them.
- **SPLIT-HARNESS:** a trunk from X1 to a breakout, two legs to X2 and X3, and
  a three-way splice on a short stub. The sheet says what is connected; where
  the hardware sits and which run carries which wire is the formboard,
  [`split-harness.formboard.json`](split-harness.formboard.json), a file of
  its own that names these instances by path. No segment lists what it
  carries: each wire's ends land on placed hardware, and its route is the run
  of segments between the two. The drawing that shows the board follows. W1,
  W2, and W3 divide at SP1, which is a component with ports of its own. The
  cut lengths and the route dimensions are separate quantities: W5 is cut
  900 mm with 1100 mm of harness to cross, and `pf check` reports it 200 mm
  short. The other four harnesses here have no formboard, and each is
  reported once as not laid out.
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
    screens = {"S": {"cores": ["1", "2", "3", "4"],
        "layers": ["foil", "braid"], "drain": "D", "drain_gauge": awg(24)}},
    ...)
```

The assembly supplies `length = mm(2500)` and lands conductor ends by
parameter (`a1` to `b4`, `aS`, `bS`) or through a `pins` dictionary of physical
ends (`A.1`, `B.S`). The cable is a module of components: cores `W1/1` to
`W1/4`, the screen `W1/S` and its drain `W1/D`, each with a net of its own from
end `a` to end `b`. An end nobody landed still exists, on a net of its own.
Pair membership is construction information and joins nothing. The drain lies
against the screen for its whole length, so the two are one potential at each
end and the cable exposes it once: landing the drain is landing the screen
end, `aS`. External earthing must still be wired.

The generic four-contact connectors and splice illustrate topology; their
manufacturer parts have not been selected. The example demonstrates connectivity
and construction records, not a completed RS-485 circuit or released harness.
Cut lengths have no inferred stripping, service-loop, or manufacturing allowance.

See the [WireViz comparison](../../work/wireviz-coverage.md) for supported features
and the remaining gaps.
