# 01 · Stand-1, as it exists

**Stresses:** nothing exotic. This is the baseline every other design is
compared against, and the place to see what v1 authoring loses and gains.

## Hardware

The reduced GN2 stand from `examples/stand-1`: a cabinet with connector X10,
terminal strip X1 and three IO cards; an 18 m field harness with a male plug
X1, cable W1 and ferrule lead ends E1; a junction box with strip X2; four short
field cables to a probe, a transmitter and two valve coils; the process line
from the GN2 supply to the vent.

## Authoring

`plant.star` is unchanged. The three modules lose their `expose` lines and
nothing else:

```python
# harness.star
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
core_map = config("core_map", dict)
length = config("length", mm, default = mm(18000))
cab = io("cab", ITF)
jb = io("jb", ITF)
A = ITF("A")
B = ITF("B")
X1 = Connector("X1", ITF = ITF, face = cab, back = A, gender = "male", pinout = pinout)
W1 = Cable("W1", ITF = ITF, A = A, B = B, length = length, core_map = core_map,
    core_colours = {"1": "WH", "2": "BN", "3": "GN", "4": "YE", "5": "GY", "6": "PK", "7": "BU", "8": "RD"})
E1 = LeadEnds("E1", ITF = ITF, a = B, b = jb, core_map = core_map)
Harness("W-FIELD-1")
```

What std does with two of those calls:

```python
# Connector: one component, one net per contact, a mating aspect
Component("X1",
    pins = {"face.1": cab.loop_p, "back.1": A.loop_p, …},
    nets = [["face.1", "back.1"], ["face.2", "back.2"], …],
    type = "pf.Connector", attributes = {"gender": "male"},
    aspects = {"part": {"kind": "connector"},
               "mating": {"face": ["face.1", …, "face.8"], "gender": "male"}})

# Cable: a module with one core component per field
Cable = Module("@pf/Cable.star")     # inside: for each field f,
#   Component(core, pins = {"a": A[f], "b": B[f]}, nets = [["a", "b"]],
#       type = "pf.Core", attributes = {"colour": …, "gauge": gauge, "length": length})
#   and aspects = {"part": {"kind": "cable", "spec": {…}}} on the module itself
```

## Records

| | v1 | v2 | Why |
|---|---|---|---|
| Instances | 59 | 75 | W1 becomes a module with 8 cores; W101 to W104 each become a module with 2 cores |
| Ports | 156 | 156 | unchanged |
| Module-owned nets | 78 + 15 bundles | 78 | bundles are gone; io fields map straight to nets |
| Component-owned nets | 62 links | 62 | one net per terminal, contact, core, ferrule and tube |
| Access records | 3 | 0 | derived |
| Mating table | 2 | 0 | derived |

The potential `fill.out`, the way the kernel stores it:

```
module nets          plant/net:fill.out            FV-201:A1, W103/1:a
                     plant/net:JB-1.fill.out       W103/1:b, X2/3:b
                     plant/net:JB-1.field.fill_out     X2/3:a, W-FIELD-1/E1/3:lead
                     plant/W-FIELD-1/net:B.fill_out    E1/3:core, W1/3:b
                     plant/W-FIELD-1/net:A.fill_out    W1/3:a, X1:back.3
                     plant/net:CAB-1.x10.fill_out   X1:face.3, X10:face.3
                     plant/CAB-1/net:back.fill_out     X10:back.3, X1/3:a
                     plant/CAB-1/net:card.fill_out     X1/3:b, A_DO:1
component nets      W103/1, X2/3, E1/3, W1/3, X1(conn), X10, X1/3(strip)
```

Seven component-owned nets join eight module-owned nets into one node of
sixteen ports. v1 stored the same
node with the same sixteen ports.

## Derived

- **Node** `fill_out`: the sixteen ports above. Identical to v1.
- **Boundary** of CAB-1, field `x10.fill_out`: inside `X10:face.3`, outside
  `W-FIELD-1/X1:face.3`. v1 needed `expose("x10", at = X10.face, kind = "connector")`
  to say the first half and derived the second.
- **Boundary** of JB-1, field `field.fill_out`: inside `X2/3:a`, outside
  `E1/3:lead`. v1 needed `expose("field", at = X2, kind = "entry")` and the
  re-export rule for child modules.
- **Mates** (library derivation over mating aspects): X10 and W-FIELD-1/X1
  share all eight face nets, one female and one male. One pair, as v1 found.
- **Findings**: mating family unstated, so compatibility is insufficient;
  pf-harness reports no formboard for W-FIELD-1. Same two findings as v1.
- **Cut list** (pf-harness): the eight `pf.Core` instances under W1, each with
  colour, gauge, length and the two contacts its ports share nets with.

## Verdict

Nothing the kernel does not have. The design is 2 lines shorter per module,
the IR has two fewer record types, and the only visible cost is 16 more
instances, all of them cores that a cut list wanted as rows anyway.
