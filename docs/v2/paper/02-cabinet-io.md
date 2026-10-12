# 02 · Beckhoff block and WAGO strip

**Stresses:** n-ary nets in real products, power contacts that run along a
block, a protective earth path that is not a wire, a fuse, and a jumper bar
that makes five terminals into one rail.

## Hardware

`examples/cabinet-io` as it stands: an EK1100 coupler, EL3204 RTD input,
EL3054 current input, EL2008 output, EL1008 input, EL9187 0 V distribution,
EL9011 end cap; a WAGO TopJobS strip with a fuse terminal, a +24 V
distribution block, and five blue blocks jumpered into a 0 V rail.

## Authoring

The library types are where the change is. Every chain of contacts becomes
one net:

```python
# v1: three chained contacts, because a link had two ends
links = [Contact("+24 V", "2", kind = "supply"), Contact("2", "4"), Contact("4", "6"), Contact("6", "8")]

# v2: one net, because a net has any number of ports
EL3054 = ComponentType("beckhoff.EL3054",
    pins = {"in1": Pin("1", Net), "in2": Pin("5", Net), "in3": Pin("3", Net), "in4": Pin("7", Net),
            "supply1": Pin("2", Net), "supply2": Pin("4", Net), "supply3": Pin("6", Net), "supply4": Pin("8", Net),
            "pc_24v": Pin("+24 V", Net), "pc_0v": Pin("0 V", Net), "pc_pe": Pin("PE", Net)},
    nets = [["+24 V", "2", "4", "6", "8"]])

EL9187 = ComponentType("beckhoff.EL9187", …, nets = [["0 V", "1", "2", "3", "4", "5", "6", "7", "8"]])
EK1100 = ComponentType("beckhoff.EK1100", …, nets = [["Up +24 V", "+24 V"], ["Up 0 V", "0 V"]])
EL3204 = ComponentType("beckhoff.EL3204", …, nets = [])          # E-bus powered, nothing passes through
TopJobS_2002_405 = ComponentType("wago.2002-405", pins = {"1": Net, …, "5": Net}, nets = [["1", "2", "3", "4", "5"]])
TopJobS_2002_1611 = ComponentType("wago.2002-1611", pins = {"p1": Net, "p2": Net}, nets = [["p1", "p2"]],
    part = {"kind": "fuse-terminal"})
```

The cabinet sheet is unchanged except that the three power-contact nets and
the PE rail are now visibly what they always were: module-owned nets with no
component behind them.

```python
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")          # the mounting rail: a junction nobody buys, so a net and not a component
coupler = EK1100("K1", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
loop = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
…
```

## Records

Two component-owned nets, as stored:

```jsonc
{"id": "plant/CAB-IO/K3/net:supply", "owner": "plant/CAB-IO/K3", "domain": "electrical",
 "ports": ["plant/CAB-IO/K3:+24 V", "plant/CAB-IO/K3:2", "plant/CAB-IO/K3:4", "plant/CAB-IO/K3:6", "plant/CAB-IO/K3:8"]}
{"id": "plant/CAB-IO/K6/net:0v", "owner": "plant/CAB-IO/K6", "domain": "electrical",
 "ports": ["plant/CAB-IO/K6:0 V", "plant/CAB-IO/K6:1", …, "plant/CAB-IO/K6:8"]}
```

v1 stored 4 and 8 link records for the same two facts.

## Derived

The 0 V node, walked from the supply:

```
PS-1:-  ─net supply.n─  X1.N1:p1
X1.N1:p1  ─net─  X1.J:1  ═X1.J═  X1.J:2 … X1.J:5  ─nets─  X1.N2:p1 … X1.N5:p1
X1.N2:p1  ═inside═  X1.N2:p2  ─net─  W-K3:a  ═inside═  W-K3:b  ─net─  K1:Us 0 V
X1.N3:p2  ─W-K4─  K1:Up 0 V  ═K1═  K1:0 V  ─net PC0─  K3:0 V, K4:0 V, K5:0 V, K6:0 V
K6:0 V  ═K6═  K6:1  ─net─  W-V2:a  ═inside═  W-V2:b  ─net─  X1.6:p2  ═inside═  X1.6:p1  ─net valve.ret─  …  FV-201:A2
```

One node. The jumper bar's five-port net, the coupler's two-port net and
the distribution terminal's nine-port net all did the same kind of work.

- **The fuse.** X1.F1 joins p1 to p2, so the +24 V node runs through it. v1
  gave the fuse no link and so cut the node there, which made "where does the
  supply reach" answer "the fuse" instead of "everything behind it". The
  rule this design fixes: **a component's net is the as-shipped state.** A fuse
  conducts; a blown fuse is a condition (design 07).
- **PE.** Every terminal's `PE` port and X1.PE's p2 sit on `pe_rail`. The
  node is correct and no instance was invented for the rail.
- **Requirements** (unchanged): `isolated(temperature.p, coil.out)` passes
  because no chain of nets joins the RTD node to the valve node; `max-length` on
  the four field cables passes; `voltage-drop` is insufficient until design 11
  implements it.
- **Spare points.** The EL3054's supply3 and supply4 are on the net but on
  no module net beyond their own. They show up as unused points of a used
  net, which is what a wiring diagram draws. They get a fresh single-port
  net each, as in v1. When the interface check bucket exists, it reports an
  open pin unless the type marks it optional (a spare supply point is) or
  the sheet wrote `NotConnected()`, so a forgotten return wire is a finding
  and a spare point is silence.

## Verdict

Nothing new. The n-ary net removed every chained contact in the Beckhoff
library and made the fuse model honest. The PE rail and the power contacts
were already nets and remain nets.
