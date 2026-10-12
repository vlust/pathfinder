# 04 · Trunk, breakout, splice, formboard

**Stresses:** the layout as a separate file in a separate format owned by a
separate crate; what the schematic has to carry so that the formboard can be
drawn; whether anything in the layout is derivable.

## Hardware

`examples/branched-harness/split-harness`: three four-contact connectors X1,
X2, X3; a three-way splice SP1; six single wires W1 to W6; a trunk from X1 to
a breakout B1, two legs to X2 and X3, and a short stub to the splice.

## Authoring, schematic

```python
x1 = TestConnector4("X1"); x2 = TestConnector4("X2"); x3 = TestConnector4("X3")
splice = Splice3("SP1")               # pins 1, 2, 3; nets = [["1", "2", "3"]]
RedWire("W1", a = x1.p1, b = splice.p1, length = mm(700))
RedWire("W2", a = splice.p2, b = x2.p1, length = mm(500))
RedWire("W3", a = splice.p3, b = x3.p1, length = mm(600))
BlackWire("W4", a = x1.p2, b = x2.p2, length = mm(1100))
ThinWire("W5", a = x1.p3, b = x3.p2, length = mm(900))
UnmeasuredWire("W6", a = x1.p4, b = x2.p3, length = mm(1100))
Harness("SPLIT-HARNESS")
```

No `Layout(...)` block. The sheet ends there. A single wire is one component
with one net; it does not need to be a module of one core.

## Authoring, formboard

A second file, read and written by the harness crate, never by the kernel:

```jsonc
// split-harness.formboard.json
{"assembly": "SPLIT-HARNESS", "units": "mm",
 "nodes": {
   "X1":  {"instance": "X1",  "at": [0, 150],   "label": "Controller end"},
   "X2":  {"instance": "X2",  "at": [760, 60]},
   "X3":  {"instance": "X3",  "at": [760, 250]},
   "SP1": {"instance": "SP1", "at": [470, 300]},
   "B1":  {"at": [420, 150], "label": "Breakout"}},        // a branch point: no instance
 "segments": {
   "S1": {"from": "X1", "to": "B1",  "length": 600, "label": "Trunk"},
   "S2": {"from": "B1", "to": "X2",  "length": 400},
   "S3": {"from": "B1", "to": "X3",  "length": 500},
   "S4": {"from": "B1", "to": "SP1", "length": 60, "label": "Splice stub"}},
 "source": "authored; not to scale"}
```

Compared with v1's `Layout(...)` this file has no `carries` lists. The
segments form a tree, every wire's two ends are at placed nodes, and a tree
has exactly one path between two nodes. So:

| Wire | Ends | Path in the tree | Carried in |
|---|---|---|---|
| W1 | X1, SP1 | X1 B1 SP1 | S1, S4 |
| W2 | SP1, X2 | SP1 B1 X2 | S4, S2 |
| W3 | SP1, X3 | SP1 B1 X3 | S4, S3 |
| W4 | X1, X2 | X1 B1 X2 | S1, S2 |
| W5 | X1, X3 | X1 B1 X3 | S1, S3 |
| W6 | X1, X2 | X1 B1 X2 | S1, S2 |

That is the `carries` table v1 asked the author to write, derived from
placement. A `carries` override stays possible for a wire that is deliberately
routed the long way, and is otherwise noise.

## Records

The schematic IR has the usual instances, ports and nets: 10 instances, 23
ports, 12 module-owned nets, 10 component-owned nets (six wires, three connectors contribute none,
the splice one). The formboard is not in the IR at all. The harness crate
joins the two by instance path.

## Derived, by the harness crate

- **Routed length** per wire: the sum of its carried segments. W5 is routed
  1100 mm and cut 900 mm: **fail**. W4 is routed 1000 and cut 1100: pass with
  100 mm of slack. W1 is routed 660 and cut 700: pass.
- **W6** has no authored length: **insufficient**, and the formboard cannot
  help, because cut length is a property of the wire, not of the route.
- **Segment contents** for the drawing: S1 carries W1, W4, W5, W6; the
  trunk's diameter is a function of those four wires' attributes.
- **Where did the splice stub length come from?** It is authored; nothing
  derives it. That is correct: it is geometry.

In the kernel, nothing changed. Nodes: `red`: X1:p1, W1, SP1 (1, 2, 3 joined),
W2, X2:p1, W3, X3:p1. The splice's n-ary net is the same shape as the
Beckhoff supply net in design 02.

## Verdict

Nothing new in the kernel, and the layout file got smaller than v1's `Layout`
because `carries` is derivable. What the schematic must carry for the formboard
to work: instance paths, each wire's two endpoint components, and the wire's
own attributes. All of which it carries for other reasons already.
