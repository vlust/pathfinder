# Relay cabinet

A Beckhoff EtherCAT I/O cabinet with four Phoenix Contact interface relays,
fed from mains by a Phoenix power supply, on Phoenix push-in terminal strips,
NS 35 rails and CD wiring ducts. Every part is a library type or part record
whose dimensions and connection data were read from its manufacturer's page.

| Tag | Part | Does |
| --- | --- | --- |
| X0 | PT 2,5 / PT 2,5 BU / PT 2,5-PE | mains L, N and PE in |
| G1 | QUINT4-PS/1AC/24DC/5 | 24 V DC, 5 A |
| F1 | PT 4-HESI (5X20) | fuses the 24 V control circuit |
| X1 | 6 × PT 2,5 + 6 × PT 2,5 BU, FBS 5-5 and FBS 2-5 bridges | +24 V and 0 V distribution |
| K1–K4 | EK1100, EL1008, EL2008, EL9011 | EtherCAT coupler, 8 inputs, 8 outputs, end cap |
| KA1–KA4 | PLC-RSC- 24DC/21 | interface relays, driven by EL2008 outputs 1 to 4 |
| X2 | 8 × PT 2,5 | four position switches into EL1008 inputs 1 to 4 |
| X3 | 4 × PT 2,5 + 4 × PT 2,5 BU | four valves, switched by the relays' NO contacts |

No wire is stated. The wiring policy in [`lib/wiring.star`](lib/wiring.star)
derives every wire from the potentials the sheet states, lands each on the
nearest free point the layout gives, sizes it at 0.75 mm² and ferrules it.
The field cables' ferrules are stated in [`plant.star`](plant.star), the
sheet that sees both ends of each cable.

## Layout

There is no layout file. The sheet ends with its `Panel`: which rail each
part is on and in what order, with the gaps between them, and the plate's
size, 400 × 520 mm. `pf-cabinet` builds exactly that and derives every
millimetre: each part's position along its rail from the datasheet widths
before it, the rails' spacing from the tallest part on each, a 40 × 60 duct
above every rail and below the last, the CLIPFIX end brackets each row asks
for, and a D-ST cover after every row of PT blocks, because the PT type
names it. The rail, duct and bracket are the project's layout policy,
[`lib/layout.star`](lib/layout.star). The bridges in X1 are placed in the
blocks they common.

A part left out of the `Panel` is reported and not placed anywhere. A
layout file put beside the sheet would win, as what someone pinned, and
the build would check it against the `Panel`.

```sh
pathfinder/run build examples/relay-cabinet/plant.star -o out/relay-cabinet
```

Open CAB-RL and choose **Layout**. Select a relay: its contacts, the coil
output and the valve it switches are the same instance as in **Schematic**.
Select a rail, a duct or an end bracket: it is mounting hardware, with its
part and its place, and no schematic. **BOM** lists each under the cabinet:
rails and ducts by cut length, brackets and covers by rail and offset, and
every ferrule against the conductor end it finishes and the contact it is
fitted at.

## What is not known

- Beckhoff states the EL9011 end cap's width, 5 mm, and no height, so
  `panel-fit` is insufficient rather than passed, and the Layout view draws
  it dashed at a nominal height.
- Phoenix's pages do not list the relay's terminal markings or the power
  supply's input and output markings. The types use A1/A2 and 11/12/14 (EN
  50005) and L/N/PE and +/−, as the devices are marked; the type docs say so.
- No enclosure is selected; the plate size is the layout's.
