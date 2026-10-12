# 03 · Belden 9842 shielded link

**Stresses:** a cable as a module of components; a screen that is both a foil
and a braid; a drain wire that is at the screen's potential along its whole
length; a screen landed at one end only.

## Hardware

`examples/harnessing/shielded-link`: two four-contact test connectors X1 and
X2, a Belden 9842 (two 24 AWG twisted pairs, overall foil and braid screen,
drain wire), pair 2 crossed at the far end, the A-end drain landed on an earth
stud, the B end of the screen left isolated.

## Authoring

```python
Belden9842 = CableType("hardware.Belden9842",
    cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24)),
             "3": Core("WHOG", awg(24)), "4": Core("OGWH", awg(24))},
    pairs = {"P1": ["1", "2"], "P2": ["3", "4"]},
    screens = {"S": {"cores": ["1", "2", "3", "4"], "layers": ["foil", "braid"], "drain": "D", "drain_gauge": awg(24)}},
    part = {"manufacturer": "Belden", "mpn": "9842"})

Belden9842("W1", length = mm(2500),
    a1 = a.p1, a2 = a.p2, a3 = a.p3, a4 = a.p4,
    b1 = b.p1, b2 = b.p2, b3 = b.p4, b4 = b.p3,
    aD = earth.PE)
```

The call is the same as v1. What `CableType` builds is not: a module.

```
W1                      module, part Belden 9842, attributes {length}
W1/1 … W1/4             pf.Core: pins a, b; net [a, b]; attributes {colour, gauge, pair, length}
W1/S                    pf.Screen: pins a, b; net [a, b]; attributes {layers: [foil, braid], length}
W1/D                    pf.Core: pins a, b; net [a, b]; attributes {colour: SN, gauge: 24 AWG, length}
W1/net:screen.a         module net: W1/S:a, W1/D:a        ← the foil-drain contact at the A end
W1/net:screen.b         module net: W1/S:b, W1/D:b
io                      a1 → net of W1/1:a, … , aS → W1/net:screen.a, aD → W1/net:screen.a,
                        bS → W1/net:screen.b, bD → W1/net:screen.b
```

The drain lies against the foil for the whole length, so screen and drain are
one potential at both ends. v1 recorded a single `shield-bond` link at the A
end only, which was a simplification. v2 says it with two module-owned nets
and no component, because the foil-to-drain contact is not a part anyone buys.

## Records

```jsonc
{"path": "DATA-LINK/W1", "kind": "module", "io": {"a1": "DATA-LINK/net:x1.1", …,
   "aS": "DATA-LINK/W1/net:screen.a", "aD": "DATA-LINK/net:pe", "bS": "DATA-LINK/W1/net:screen.b", "bD": "DATA-LINK/W1/net:screen.b"},
 "attributes": {"length": {"value": 2500, "unit": "mm"}},
 "aspects": {"part": {"kind": "cable", "manufacturer": "Belden", "mpn": "9842", "spec": {…}}}}
```

Wait: `aD` was passed the earth net, and `aS` was not passed, yet both name
the same junction. The record above is wrong as written, and that is the
finding of this design.

Two ways out were considered. An io-alias rule (two fields on one net, the
parent may bind either, binding both to different nets is an error) was
drafted and then dropped: a kernel rule for one cable type, with an awkward
interaction with nominal interface typing. The answer kept is simpler:
**one junction, one io name.** The cable exposes the screen end once, as
`aS`, and the drain is internal, already on that net. "Land the drain on
PE" is written `aS = earth.PE`, which is physically exactly what happens.
Corrected:

```jsonc
"io": {"aS": "DATA-LINK/net:pe", "bS": "DATA-LINK/W1/net:screen.b"}
```

and `W1/S:a`, `W1/D:a` both sit on `DATA-LINK/net:pe`. The module-owned
`screen.a` net never materialises because the parent supplied one. A
braid-only cable exposes the same `aS` and has no drain child; a foil-only
cable exposes `aS` and the only thing on it inside is the drain.

## Derived

- **Node** `PE`: `PE1:PE`, `W1/S:a`, `W1/D:a`, and through the two nets
  `W1/S:b`, `W1/D:b`. The B end of the screen is on the earth node, which is
  physically true: it is at earth potential, it is just not *landed* on
  anything at X2. "Landed" is a boundary question (is any port outside W1 on
  the screen.b net: no), not a node question.
- **Node** `pair 2`: `X1:p3`, `W1/3:a`, `W1/3:b`, `X2:p4`. The crossing is
  in the parent's nets, where v1 had it too.
- **Twisting and screening** are attributes of W1 and its cores (`pair: P1`,
  `screens.S.cores`), which is all a formboard or an EMC check needs, and
  which answers the earlier question of where "twisted" lives: on the
  schematic, as attributes, not in the layout.
- **Cut list**: six rows under W1 (four cores, screen, drain), each with its
  gauge and the contact at each end or "unterminated".

## Verdict

Nothing new, after one false start. A junction gets one io name, which is
a library convention, not a kernel rule. Everything else was ordinary
modules, components and nets. The one-sided shield-bond of v1 was a
modelling error that the module form made visible.
