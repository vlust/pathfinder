# STAND-1 telemetry mapping (generated)

`pf export telemetry //plant.star`. The central artifact (pathfinder.md §8):
a query result, never authored. Read forwards (signal → where it lives) by
control code and backwards (`device_id` + channel → what it means, through
which pins) by the observability layer and the harness browser.

The mapping is a tree, not a flat table: `FV-201.cmd` is a raw card channel
*owned* by `PB-201`, which consumes `PT-101.pressure`.

## Signals

| signal | tag | quantity | dir | device_id | channel | encoding (bus → value) | owner |
|---|---|---|---|---|---|---|---|
| `TT-101.temperature` | TT-101 | temperature / °C | in | `ec:2` | `ch0` | i16 × 0.1 | – |
| `PT-101.pressure` | PT-101 | pressure / bar | in | `ec:3` | `ch0` | i16 [0,32767] → 4–20 mA ∘ 4–20 mA → 0–60 bar | – |
| `FV-201.cmd` | FV-201 | boolean | out | `ec:4` | `ch0` | pdo bit | `PB-201` |
| `FV-201.setpoint` | FV-201 | pressure / bar | in | `plc-1:PB-201` | `setpoint` | f32, persisted | – |
| `FV-201.hysteresis` | FV-201 | pressure / bar | in | `plc-1:PB-201` | `hysteresis` | f32, persisted | – |
| `FV-201.enable` | FV-201 | boolean | in | `plc-1:PB-201` | `enable` | bool | – |
| `FV-201.state` | FV-201 | enum {off, filling, holding, fault} | out | `plc-1:PB-201` | `state` | u8 | – |
| `VV-202.cmd` | VV-202 | boolean | out | `can:0x21` | `out0` | od 0x6200:1 bit 0 | – |
| `VV-202.current` | VV-202 | current / mA | in | `can:0x21` | `cur0` | u16 × 1.0 | – |
| `can:0x21.vbus` | *(untagged)* | voltage / V | in | `can:0x21` | `vbus` | u16 × 0.01 | – |

Consumes: `PB-201 ← PT-101.pressure`.

Unconnected channels (not signals, listed so nothing is invisible):
`ec:2/ch1`, `ec:3/ch1`, `ec:4/ch1..ch7`, `can:0x21/out1..out3`, `can:0x21/cur1..cur3`.

## Paths

Every hop is a pin or a segment. `→` is a net or segment, `⇄` is a mated
connector face, `⇒` is a declared conditional behaviour (the trace assumed
`energised`). The path is what `pf trace` highlights and what the
continuity tester is generated from.

**`TT-101.temperature`** (`ec:2/ch0`, bound to `A_RTD.inputs[0]`)

```
TT-101:1,2 → W101{WH,BN} → JB-1.X2:1,2 (b) → JB-1.X2 → JB-1.X2:1,2 (a) → JB-1.W… → JB-1.X1:1,2
  ⇄ W-FIELD-1.X2:1,2 → W-FIELD-1.W1{WH,BN} → W-FIELD-1.X1:1,2
  ⇄ CAB-1.X10:1,2 → CAB-1.W… → CAB-1.X1:1,2 (b) → CAB-1.X1 → CAB-1.X1:1,2 (a) → CAB-1.W… → A_RTD:1,2
```

**`PT-101.pressure`** (`ec:3/ch0`, bound to `A_AI.inputs[0]`)

```
PT-101:1,2 → W102 → JB-1.X2:3,4 → … → JB-1.X1:3,4 ⇄ W-FIELD-1.X2:3,4 → W-FIELD-1.W2 → W-FIELD-1.X1:3,4
  ⇄ CAB-1.X10:3,4 → … → CAB-1.X1:3,4 → … → A_AI:1,2
```

**`FV-201.cmd`** (`ec:4/ch0`, bound to `A_DO.outputs[0]`, owned by `PB-201`)

```
A_DO:1 → CAB-1.W…{BU} → K1.A1  ⇒  K1:14 → CAB-1.W…{RD} → CAB-1.X1:5 → … → CAB-1.X10:5
  ⇄ W-FIELD-1.X1:5 → W-FIELD-1.W3 → W-FIELD-1.X2:5 ⇄ JB-1.X1:5 → … → JB-1.X2:5 → PB-201.W → FV-201:1
return: FV-201:2 → PB-201.W → JB-1.X2:6 → … ⇄ … → CAB-1.X1:6 → CAB-1.W…{BU} → F1 → G1.-
```

**`VV-202.cmd`** (`can:0x21/out0`, bound to `VDB-1.outputs[0]`, implemented by `U1.PA0`)

```
VDB-1.U1.PA0 → VDB-1.U10.IN  ⇒  VDB-1.U10.OUT → VDB-1.J2:1 → CAB-1.W… → CAB-1.X1:7 → … → CAB-1.X10:7
  ⇄ W-FIELD-1.X1:7 → W-FIELD-1.W4 → W-FIELD-1.X2:7 ⇄ JB-1.X1:7 → … → JB-1.X2:7 → W104 → VV-202:1
```

The trace runs from a microcontroller pin on a PCB to a valve coil in the
field through a board connector, a cabinet, a harness and a junction box,
and every one of those was authored as an ordinary module.

## Cross-domain

Because `FV-201` declares `passage(a, b, when = energised(coil))`, the same
query continues into the fluidic domain on request:

```
pf trace FV-201.cmd --through fluidic
… → FV-201:1 [coil] ⇒ FV-201.a→b : node F3 ⇒ node F4 {TK-100, PT-101, TT-101, VV-202.a}
```

which is how a UI can answer "what does this output actually pressurise".
