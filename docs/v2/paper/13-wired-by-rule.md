# 13 · Cabinet IO, wired by rule

**Stresses:** wires that nobody authors. Typed nets as the one kernel
addition, a wiring policy as the one new kind of authored fact, and a
lowering pass that turns logical nets into conductors and is checked by
node equivalence. Written 14 October 2026, after the conversation that
decided typed nets.

## Hardware

Design 02's cabinet, `examples/cabinet-io`, unchanged as hardware: the WAGO
TopJobS strip X1 (eight through blocks, a fuse block, a four-point +24 V
distribution block, five blue blocks jumpered into a 0 V rail) and the
Beckhoff block K1 to K7. Inside it today are thirteen authored hook-up
wires: W-F1, W-K1 to W-K4, W-T1, W-T2, W-P1, W-P2, W-V1, W-V2, W-S1, W-S2.

The question is whether those thirteen wires, their colours, gauges,
lengths and end terminations can all be derived from a sheet that only
says which points share a potential, and whether the result can be proven
to be the same circuit.

## The levels

```
L1  logical    the sheet: devices, strip, typed nets, port joins, a policy
      │ pf-wiring realize: which nets need conductors, where they land, colour, gauge
L2  physical   conductors and joints; every net is one landing or one mate
      │ pf-cabinet: placement → routed lengths (design 12)
      │ pf-wiring terminate: ferrules from landing tables
L3  ready      lengths, terminations, cut list
```

Each level is a whole design that passes the kernel's four invariants. The
evaluator produces L1; passes produce the rest. A pass reads the level above
and never edits the sheet.

## Authoring, L1

### Net classes: the kernel addition

`net(domain)` gains an optional class. A class is a word, like a domain: the
kernel stores it and never reads it.

```python
# lib/interfaces.star
Dc24 = net("electrical", class = "dc24v")
Dc0 = net("electrical", class = "dc0v")
Pe = net("electrical", class = "pe")

Dc24V = interface(p = Dc24, n = Dc0, pe = Pe)        # was (p = Net, n = Net, pe = Net)
DigitalIn24V = interface(feed = Net, sig = Net)      # unchanged
```

Classes are stated sparingly, where the author knows them: here, on the
cabinet's supply interface and on two nets of the sheet. Everything else
gets its class from the potential it ends up in (below). `Rtd2Wire`,
`Loop420` and `DigitalOut24V` in the shared hardware library stay untyped.

### The policy: the one new kind of authored fact

```python
# lib/wiring.star — one per project, not per cabinet
load("@hardware/cables.star", "hookup_wire")

ControlWiring = WiringPolicy(
    wire = hookup_wire,                       # the conductor type to instantiate
    gauge = mm2(0.5),
    colour = {"dc24v": "RD", "dc0v": "BU", "pe": "GNYE"},
    default_colour = "WH",                    # any potential with no class
    strategy = Star(hub = "terminal-block"),
    ends = "ferrule-if-stranded",
    designators = "W{n}")
```

`WiringPolicy` is std; it returns a value. `Cabinet(name, wiring = …)`
writes it as the module's `wiring` aspect, and a child module that states
no policy uses its nearest ancestor's.

The colours reproduce what this cabinet's sheet already did (red supply,
blue return, white signal). They are this project's convention, not a
norm; a project following EN 60204-1 writes different words here and every
cabinet follows.

### The sheet

The strip, the fuse, the distribution block and the EtherCAT block are
unchanged: they are hardware choices. The thirteen wire statements and the
three wire types go. In their place, each terminal point a wire used to
reach is passed directly to the point at its other end, or both are put on
one typed net.

```python
supply = io("supply", Dc24V)
temperature = io("temperature", Rtd2Wire)
pressure = io("pressure", Loop420)
valve = io("valve", DigitalOut24V)
position = io("position", DigitalIn24V)

pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")

# --- Supply: fuse, +24 V distribution, 0 V rail ------------------------------
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
fuse = TopJobS_2002_1611("X1.F1", p1 = supply.p, p2 = fused, purpose = "24 V DC control supply")
TopJobS_2002_1401("X1.L", p1 = fused, purpose = "+24 V distribution")
zero = [TopJobS_2002_1204("X1.N1", p1 = supply.n, p2 = zero_v, purpose = "0 V rail")] + [
    TopJobS_2002_1204("X1.N%d" % (i + 2), purpose = "0 V rail") for i in range(4)]
TopJobS_2002_405("X1.J", pins = {str(i + 1): zero[i].p1 for i in range(5)})
TopJobS_2002_1207("X1.PE", p1 = supply.pe, p2 = pe_rail)

# --- EtherCAT block ----------------------------------------------------------
# Us and Up both from the fused rail: two wires, so the separation stays visible.
coupler = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
rtd = EL3204("K2")
loop = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
outputs = EL2008("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
inputs = EL1008("K5", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
returns = EL9187("K6", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
EL9011("K7")

# --- Field strip ---------------------------------------------------------------
# Point 1 faces the field, point 2 is joined to the point that reads or drives it.
TopJobS_2002_1201("X1.1", p1 = temperature.p, p2 = rtd.ch1_p)
TopJobS_2002_1201("X1.2", p1 = temperature.n, p2 = rtd.ch1_n)
TopJobS_2002_1201("X1.3", p1 = pressure.p, p2 = loop.supply1)
TopJobS_2002_1201("X1.4", p1 = pressure.n, p2 = loop.in1)
TopJobS_2002_1201("X1.5", p1 = valve.out, p2 = outputs.out1)
TopJobS_2002_1204("X1.6", p1 = valve.ret, p2 = returns.p1)
TopJobS_2002_1201("X1.7", p1 = position.feed, p2 = fused)
TopJobS_2002_1201("X1.8", p1 = position.sig, p2 = inputs.in1)

CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-IO", wiring = ControlWiring)
```

The supply section moved above the field strip so that the supply nets exist
before the strip names them; that is the only reordering.

### What the author no longer states

| Fact | Today (L2 authored) | L1 |
|---|---|---|
| wire statements | 13 | 0 |
| wire types | 3 (`Signal`, `Positive`, `Return`) | 0; the policy names one |
| designators | 13 | 0; policy numbering, kept stable by the lock |
| colours | 13, by choice of type | 0; from class |
| gauges | 13, implicit in the type | 0; from policy |
| lengths | 13, estimated by hand | 0; from layout |
| end terminations | 0, never stated | 0; derived |
| typed nets | 0 | 2 in the sheet, 3 interface fields in the project library |
| policy | none | 1 per project |

The wiring section, about thirty lines with its comments, goes. The bigger gain is what cannot go
stale: 52 values that used to be retyped whenever the layout or a
convention changed.

## Records, L1

One kernel change: the net record gains an optional `class`.

```jsonc
{"id": "plant/CAB-IO/net:+24V-F", "owner": "plant/CAB-IO", "domain": "electrical",
 "class": "dc24v", "name": "+24V-F"}
```

How a net gets its class, all of it:

- A net made from a typed net takes its type's class (`fused`, `zero_v`).
- A net passed into an io field whose type has a class takes that class
  (`supply.p` is `dc24v` because `Dc24V.p` is `Dc24`).
- Two different classes on one net is a finding, and the net keeps the
  first one stated. This is a check, not an invariant: a design that
  mislabels a net still exists.
- A net made by a port join (`p2 = rtd.ch1_p`) has no class. Most nets in
  this sheet are like that.

The written reason this is a field and not an aspect: a class is stated
with the net's type and travels with an interface field into whichever
module ends up owning the net, exactly like `domain`. As an aspect it would
have to be keyed by net id on the owning module, written by whichever
module happens to own the net, and could dangle. Every lowering pass reads
it. The kernel stores the word and never compares it with anything.

The L1 design has the same instances as today minus the thirteen wires, and
fewer, larger module nets: `+24V-F` has five ports (X1.F1:p2, X1.L:p1,
K1:Us+, K1:Up+, X1.7:p2), where today five nets of two ports join them
through four wires.

## Derived

### Landing tables: the type data the passes read

Every pass below reads one table from the types table, written once per
type by its library. It says which ports take a conductor, how many, and
how they must be terminated:

```jsonc
"wago.TopJobS_2002_1201": {"pins": {…}, "landing": {
  "p1": {"conductors": 1, "gauge": ["0.25 mm2", "4 mm2"], "strip": ["10 mm", "12 mm"],
         "ends": [{"stranding": "solid", "termination": "bare"},
                  {"stranding": "fine", "termination": "ferrule", "gauge": ["0.25 mm2", "2.5 mm2"]}]},
  "p2": {…same…}}}

"beckhoff.EL3054": {"pins": {…}, "landing": {"1": {…}, "2": {…}, …},
                    "construction": ["+24 V", "0 V", "PE"]}
```

The ranges are the ones `wago.star` already states in prose; the Beckhoff
values have to be taken from its documentation before this can run.
`construction` lists ports joined by mounting rather than by a conductor:
power contacts, rail feet. A port in neither list takes no conductor.

The PE block 2002-1207 reaches the rail through its foot, so its p2, which
`wago.star` models as a clamping point today, is a `construction` port; the
library has to say so, or the PE-RAIL net looks like it needs a wire.

`wago.TopJobS_2002_1611` also says `"separates": true`. Its net still joins
p1 and p2, so the node runs through the fuse, as design 02 decided, but
the two sides are different potentials.

### Potentials and groups

Two derivations in `pf-assemblies`, beside mates. The kernel's node is
unchanged and knows nothing of either.

- **Potential:** ports joined through nets, except component nets whose type
  says `separates`. A node is one or more potentials. This is what a class
  belongs to: a potential's class is the class of any net in it, and two
  different classes in one potential is a finding.
- **Group:** ports joined *without a conductor*, through component nets and
  through module nets that are already physical, meaning every port on them
  is a `construction` port (PC24, PC0, PE-RAIL). Points in one group are
  interchangeable landing positions: the four points of X1.L, the five
  blocks of the jumpered rail, the 0 V points of K6 and the power contacts
  behind them.

The potentials of L1, with their classes:

| Potential | Class | From |
|---|---|---|
| supply +24 V, X1.F1:p1 side | dc24v | `Dc24V.p` |
| +24V-F: X1.F1:p2, X1.L, K1:Us+, K1:Up+ → PC24 → K3 supply points → X1.3, and X1.7 | dc24v | `fused` |
| 0 V: X1.N1 to N5, K1:Us−, K1:Up− → PC0 → K6 points, X1.6 | dc0v | `zero_v`, `Dc24V.n` |
| PE | pe | `Dc24V.pe` |
| RTD +, RTD −, loop −, valve out, switch sig | none | default |

The loop's positive lead is in +24V-F: X1.3:p2 is joined to K3's supply
point 1, which is on K3's own supply net, which the power contacts feed.
That is physically true, and it matters below.

### Realization

A module net needs conductors when its ports fall into two or more groups
and every one of those groups has a free landing point. A net with several
groups where one has no free point (all its points full, or only
`construction` ports) cannot be realized, and that is a finding naming the
group. For each realizable net, inside an assembly whose policy the pass
finds:

1. **Groups.** Split the net's ports by group.
2. **Hub.** The strategy `Star(hub = "terminal-block")` takes the group
   containing a terminal block with the most free points, if one exists.
   Otherwise the groups are chained in the order the sheet names them.
3. **Spokes.** One conductor from the hub to every other group, in the
   order the sheet first names them.
4. **Points.** Each conductor end lands on the point the sheet named, while
   it has capacity. When it is full, the end moves to the group's next free
   point in pin order. A group's other points are never preferred over the
   one the author wrote.
5. **Conductor.** One instance of the policy's `wire` type, with colour from
   the potential's class, gauge from the policy, and identity from its two
   end points.
6. **Joints.** The L1 net is replaced by one net per landing. The module's
   `realized` aspect maps the L1 net to the joint nets and conductors that
   replaced it.

Applied to the sheet:

| L1 net | Groups | Hub | Conductors |
|---|---|---|---|
| +24V-F | X1.F1:p2 · X1.L · K1:Us+ · K1:Up+ (PC24) · X1.7 | X1.L, 4 free | X1.L:p1–X1.F1:p2, X1.L:p2–K1:Us+, X1.L:p3–K1:Up+, X1.L:p4–X1.7:p2 |
| 0V | rail X1.N1–N5 · K1:Us− · K1:Up− (PC0) | rail, 5 free | X1.N1:p2–K1:Us−, X1.N2:p2–K1:Up− |
| eight port joins | two groups each | none, chain | one conductor each, on the named points |

That is thirteen conductors, the same thirteen as today, landing where the
sheet landed them, with one exception.

**Today's sheet lands W-K3 and W-K4 on X1.N2 and X1.N3**; the rule lands
them on X1.N1 and X1.N2, because the author named X1.N1:p2 and the rail's
next free point is N2:p2. All rail points are in one group, so it is the
same circuit. If the shop wants N2 and N3, the sheet names `zero[1].p2`
instead of putting `zero_v` on N1, or the lock says so.

### A derived conductor, as stored

```jsonc
{"path": "plant/CAB-IO/W3", "parent": "plant/CAB-IO", "kind": "component",
 "type": "hardware.HookupWireRD05",
 "attributes": {"colour": "RD", "gauge": "0.5 mm2", "length": "180 mm"},   // length illustrative
 "provenance": {"colour": {"origin": "derived", "tool": "pf-wiring"},
                "gauge": {"origin": "derived", "tool": "pf-wiring"},
                "length": {"origin": "derived", "tool": "pf-cabinet"}},
 "aspects": {"conductor": {"a": "a", "b": "b"}}}

// on plant/CAB-IO
"aspects": {"realized": {"net:+24V-F": {
  "rule": "star", "hub": "plant/CAB-IO/X1.L",
  "conductors": ["W1", "W2", "W3", "W4"],
  "joints": ["net:+24V-F.1", "net:+24V-F.2", …]}}}
```

The conductor is the same record an authored wire is: same type, same
`conductor` aspect, same attributes. Its designator `W3` is policy
numbering; its identity, which the lock keys on, is its two end points,
`X1.L:p3–K1:Up+`. A consumer that does not care where a wire came from
reads it exactly as it reads W-T1 today. The viewer reads `realized` to
show the logical lens: one net `+24V-F` where the physical lens shows four
wires.

### The proof: node equivalence

The passes are trusted because one check runs after each of them: the nodes
of L2 equal the nodes of L1, port for port. Realization only ever splits a
net into joints joined by conductors whose own net joins their two ends, so
any difference is a bug in the pass, not a property of the design. The same
check holds between this L2 and `examples/cabinet-io` as written today:
every node has the same ports, and only W-K3 and W-K4 moved within the rail.

Two consequences:

- **Realization is the identity on every existing example.** It runs only
  in assemblies that have a policy, and none does today, so
  `realize(design) == design` for all of them. That is the conformance
  test for the pass, and it needs no new fixture. Giving cabinet-io as it
  stands a policy is the identity too: every net there is already a landing
  (one conductor end, one contact) or physical by construction. Giving
  stand-1's CAB-1 one is not: it joins strip points straight to card pins
  with no wire between them, and the pass would add eight. That is correct,
  and a second test.
- **Mixed authoring needs nothing extra.** An authored wire makes its two
  nets landings; realization leaves landings alone. Write W-T1 by hand,
  with its own colour and name, and the pass derives the other twelve.

### Lengths, terminations, the lock

- **Lengths** come from design 12's estimator, reading the L2 conductors and
  the layout file, written as `length` with provenance `pf-cabinet`. Design
  12's back-annotation question is the same one; the answer there,
  derived values that consumers cannot tell from authored ones, is the
  answer here for whole instances.
- **Terminations.** Hook-up wire is fine-stranded and every landing above
  takes one conductor, so `ferrule-if-stranded` gives 26 single 0.5 mm²
  ferrules, one per end, strip length from the ferrule. The BOM gets one
  line of 26. Nothing in this cabinet asks for a twin ferrule; with a
  three-point distribution block instead of four, the star would need two
  ends on one X1.L point, and that is design 14.
- **The lock.** `pf lock` writes the realized topology, designators, and
  derived terminations to `cabinet-io.wiring.lock.json`, which the passes
  read as input. A locked conductor keeps its designator and landing
  points; a rebuild checks it against the rule rather than re-choosing it,
  and a rule that now disagrees is a finding and a diff, never a silent
  change on the shop floor.

## Findings

- **W9 (W-P1 today) derives red; the sheet makes it white.** The
  transmitter's positive lead is fed from K3's supply point, which is on
  the +24 V potential, so the class rule colours it red. The author chose
  white because it is "the loop". Either is a defensible convention. The
  finding is the useful part: a colour that encodes function and a colour
  that encodes potential disagree, and a derived design makes the
  disagreement visible instead of leaving it to whoever drew it.
- **Gauge on +24V-F is unverified.** The fuse block names no fuse, so no
  rating bounds the potential behind it, and the 0.5 mm² from policy cannot
  be checked against anything. Insufficient, not a fail; it resolves when
  the fuse is stated.
- **Beckhoff landing tables are missing** from the hardware library today,
  so for this design to run, terminations at K-side ends would be
  insufficient until they are written.

## What the design had to contain

Which points share a potential, two typed nets, the class on three
interface fields, landing tables in the types, and one policy per project.
Everything else (thirteen conductors, their colours, gauges, designators,
lengths, and 26 ferrules) came from those.

## Verdict

One kernel addition: an optional `class` on the net record, stored and never
read. Everything else is outside the kernel:

- `pf-assemblies` gains two derivations beside mates: potentials and groups.
- A new `pf-wiring` crate has two passes, realize and terminate, plus the lock.
- Library types gain landing tables.
- std gains `WiringPolicy` and `Star`.

Realization is checked by node equivalence and is the identity on every
existing example. This cabinet's thirteen wires are re-derived where the
sheet had them, except for one move inside a jumpered rail, which is the
same circuit, and one colour, which is a real disagreement in conventions
that the derivation surfaced.

## Open

| | Question | Where |
|---|---|---|
| 1 | An io net with several contacts inside the module (put `rtd.ch1_p` straight on `temperature.p`): which inside contact is the entry the outside conductor lands on? This sheet sidesteps it by naming the strip's field point. A rule ("the terminal block group is the entry") is plausible and untested. | design 15, cabinet entry |
| 2 | Deriving hubs themselves: when a potential's fan-out exceeds every group's free points, add a distribution block, rather than report it. That is the first pass that creates hardware instead of wiring it. | later |
| 3 | Gauge before and after a protective device: one class `dc24v` on both sides, so policy cannot size them differently yet. Class plus "downstream of" is the likely key. | with the first fuse rating |
| 4 | The jumper bar sits on p1 of each rail block in `wago.star`, which makes p1 look occupied. TopJobS jumpers use a separate slot. The library should give the slot its own port. | wago.star |
| 5 | Two design files per build (L1 and L2) or one with the `realized` aspect. This design wrote both; the viewer needs only L2 plus the aspect. | pf-wiring |
| 6 | Sheet order decides spoke and point order. It is deterministic but fragile under edits; the lock makes it stable, and a layout-distance rule would make it better once layout runs before realization. | pf-wiring |
