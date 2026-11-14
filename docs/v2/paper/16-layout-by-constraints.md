# 16 · Layout by constraints

**Stresses:** a cabinet layout nobody draws. Constraints stated in the sheet
as values, a layout policy per project, a solver in `pf-cabinet` that places
what the constraints leave open, and the layout file reduced to what the
author pinned. The question behind it is the user's, 14 November 2026: a
basic layout crate should need many constraints to place anything, a clever
one none at all, and the same sheet should build under either. Written the
same day, against a prototype of the middle tier run on the relay cabinet.

Number 15 stays reserved for the open question of which contact a cable
lands on when a cabinet's io net reaches several inside it (the cabinet
entry, listed open in [decisions.md](../decisions.md)).

## Hardware

`examples/relay-cabinet`, as built on 14 November: mains strip X0, the
QUINT4 supply G1, fuse block F1, the EtherCAT block K1 to K4, relays KA1 to
KA4, the 24 V distribution strip X1 with its four bridges, and the field
strips X2 and X3. Forty-one parts take rail; four bridges sit in their
blocks. Every part states its width and height except K4, the EL9011,
whose height Beckhoff does not publish.

Its layout today is authored whole: a 400 × 520 mm plate, three rails, four
ducts, and every part listed on its rail in order. `pf-cabinet` packs those
lists from datasheet widths and checks the result, and decides nothing.

## The levels

Wiring already works the way this question asks for
([13, wired by rule](13-wired-by-rule.md)): the sheet
states potentials, a policy derives the wires, `pf lock` pins them, and
what is authored beats what is derived. Layout takes the same shape, one
level earlier:

```
L1  logical    the sheet: parts, potentials, requirements, policies
      │ pf-cabinet place: groups, rails, ducts, plate     ← reads L1, never wires
L1+ placed     every part has a position: pinned, or solved
      │ pf-wiring realize: each wire lands on the nearest free point by layout distance (unchanged)
L2  physical   conductors and joints
      │ pf-cabinet: lengths, rail-fill, panel-fit; pf-wiring terminate
L3  ready
```

The place pass reads potentials, boundaries, construction joins and net
classes, which all exist at L1. It does not read wires, because wires are
landed by where the parts are; that would be a cycle. Where it needs a
wire length to judge a layout, it estimates one per potential, as the
`Star` strategy would wire it, from the positions it is trying.

## Authoring

### The policy: once per project

```python
# lib/layout.star
load("@pf/layout.star", "LayoutPolicy")
load("@hardware/phoenix.star", "NS_35_7_5_PERF", "CD_40X60_CUS", "CLIPFIX_35")
load("@hardware/rittal.star", "AX_PLATES")          # not sourced yet; see Open

ControlLayout = LayoutPolicy(
    rail = NS_35_7_5_PERF,            # what every rail is cut from
    duct = CD_40X60_CUS,              # above every rail and below the last
    end = CLIPFIX_35,                 # at both ends of every row
    plates = AX_PLATES,               # the sizes a plate can be
    gap = mm(10),                     # least space between two rows on a rail
    spare = 0.2,                      # share of every rail left free
    clearance = mm(10),               # between a part and a duct
    margin = mm(30))                  # from the plate's edge to a rail's ends
```

There is no notion of a "supply", "control" or "field" zone here. An
earlier draft of this design had one (`flow`), and nothing in the records
can say which zone a part is in: it would have been a label the author
attaches by hand under another name. What a part's place depends on is
below, under *Where a group goes*, and all of it is in the records.

`Cabinet(name, wiring = ControlWiring, layout = ControlLayout)` writes it as
the module's `layout` aspect, inherited by assemblies inside it as `wiring`
is. Everything in it is a value: the parts are the library's records, not
names.

What belongs to a part stays in the library, not here. That a PT 2,5 strip
is closed by a D-ST 2,5 cover is a fact about the PT family, so the type
says it (`accessories = {"end-cover": D_ST_2_5}`); that a QUINT4 needs free
space above and below for its convection is a fact from its datasheet, so
its part says it (`clearance = (mm(50), mm(50))`, not yet sourced).

### The cable entry: a physical fact

Where cables come into the cabinet is a fact about the enclosure: its gland
plate or cable entry is on one side. It belongs on the enclosure's part,
like its plate size (`entry = "bottom"`), and the layout reads it from the
enclosure instance the cabinet contains. A cabinet with no sourced
enclosure states it once, `Cabinet(..., entry = "bottom")`, until it has
one. It is the one direction the solver is given; everything else is
measured from it.

### Constraints: in the sheet, as requirements

A constraint is something the solver must respect and something a pinned
layout can violate. That is what a requirement already is: a named check
with subjects and parameters, which an engine verifies. So constraints are
requirements, and std gives them their own words:

```python
Row(coupler, inputs, outputs, endcap)       # on one rail, together, in this order
Group(KA1, KA2, KA3, KA4)                   # on one rail, together, in any order
Row(field, Gap(mm(10)), valves, spare = mm(40))   # a fixed space inside; 40 mm kept free at its end
Rail(Row(x0), Gap(mm(10)), Row(G1))         # one rail's contents, from the left
Apart(mains, fused, mm(20))                 # kept apart, measured edge to edge
Plate(max = (mm(600), mm(800)))
```

`Row` and `Group` say which parts sit together and, for a row, in what
order; neither says where. Along a rail every millimetre comes from
somewhere stated: part widths, brackets and covers, a `Gap` the author
wrote inside a row, the policy's `gap` between rows, and spare space. Spare
space is what keeps a rail usable after it is built: the policy keeps a
share of every rail free, and a row may reserve its own at its end for
the blocks it will grow by. What is left over is slack, and slack is the
solver's: by default it collects at the end of a rail away from the cable
entry, and a tier that optimises may move rows along the rail to shorten
wires, never into another row's spare. A `Gap` is never slack: it is
kept as written.

Each is `require("row", at = [...])` and so on underneath: subjects are
components, written as their ids, and an unknown check is reported
unverified as any requirement is. `pf-cabinet` implements the layout checks
and reads them twice, as input to the solver and as findings on whatever
layout results, pinned or solved. No new aspect, and no constraint that is
silently ignored.

### The layout file: pins and a lock

`cabinet.layout.json` keeps its format. What changes is what it means:
everything in it is authored, so it is pinned; the solver places the rest.
A file that places everything leaves the solver nothing to do, which is
every layout file today. `pf lock` writes the solved layout into it, so a
cabinet that has been built does not move when a solver gets cleverer; a
lock the rules now disagree with is a finding, as a wiring lock is.

A layout editor, when there is one, writes this file. Dragging a part pins
it.

## The ladder

No tier ever needs a coordinate in the sheet. The sheet says what belongs
together and in what order; millimetres come from the parts' datasheets,
the policy, and the solver. A coordinate is only ever a pin, in the layout
file, where an editor or the author put a part on purpose.

A solver tier is defined by what it needs. Each tier accepts everything the
one below it accepts, so a sheet written for a basic solver builds under a
clever one, and a sheet written for a clever one builds under a basic one
with a finding that says what is missing. A constraint always wins over
what a tier would have chosen: however clever the solver, a layout
described exactly is built exactly.

| Tier | Needs | Decides | When something is missing |
|---|---|---|---|
| **v0 explicit** | Every part on a stated `Rail`, in order; the rails in order | Every position along each rail, the rails' spacing from the tallest part on each, ducts, brackets and covers, the plate size if none is stated | `layout-solve` insufficient: "KA1, KA2, KA3, KA4 are on no rail"; those parts are listed unplaced and the rest is laid out |
| **v1 greedy** | The policy and the cable entry; a `Row` only where order matters and cannot be derived | Groups, which group goes on which rail, rails, ducts, plate size | The same finding, naming only what it cannot derive |
| **v2 optimise** | The policy and its cost weights | The layout with the lowest cost under the constraints | Nothing; a constraint it cannot meet is a fail |

### Exactly as described: the relay cabinet's layout as constraints

v0 has to build any layout the author can describe, including one a
cleverer tier would not choose. The relay cabinet's layout, as it was
drawn by hand, written as constraints:

```python
Panel(
    Rail(Row(x0), Gap(mm(10)), Row(G1, ends = None), Gap(mm(10)),
         Row(F1), Gap(mm(15)), Row(K1, K2, K3, K4, ends = "right")),
    Rail(Row(relays), Gap(mm(15)), Row(plus + minus)),
    Rail(Row(switches), Gap(mm(20)), Row(valves)),
    plate = (mm(400), mm(520)))
```

`Panel` lists the rails from the top; `Rail` lists what is on one rail from
the left; `Row` is parts that stand together, closed by the policy's end
brackets unless it says otherwise (`ends = None`, `ends = "right"`), and by
its family's end cover where the library names one. A `Gap` inside a `Rail`
is space along it; a `Gap` between two `Rail`s is space between them. No
coordinate is written.

Built by v0 this gives every position along every rail exactly as the
hand-drawn file has it, measured from the rail's start, because those were
already computed from widths, brackets, covers and the same gaps. Where a
rail starts is the policy's margin from the plate's edge (`margin = mm(30)`
reproduces the drawn file). Vertically, v0 stacks each rail as close
under the duct above it as its tallest part allows, so R1, R2 and R3 sit
at 115, 280 and 407 mm from the top where the drawn file put them at 130,
310 and 450, and the 35 mm left at the bottom of the 520 mm plate is slack.
An author who wants the drawn spacing writes it as a `Gap` between rails.

### Which parts form a group

| Group | Derived from |
|---|---|
| K1 to K3 | Joined by `construction` ports, the power contacts that join by mounting |
| X1 | Twelve blocks commoned by bridges: construction joins again |
| KA1 to KA4 | One type, each driven from the same card |
| X2, X3 | Blocks of one family whose field points are on the cabinet's io |
| K4 | Nothing: it has no pins. Its kind, `bus-end-cap`, says it closes a block |

Two things it cannot derive: the bus order of K1 to K4, which is the E-bus
sequence and lives in no record, and which end of a row K4 closes. One
`Row(coupler, inputs, outputs, endcap)` states both. That is the reason the
trivial autolayout of [12, cabinet layout](12-cabinet-layout.md) was never
built ("the records keep no instantiation order"), answered with a value
instead of by recording order: the sheet that knows the order says it once.

### Where a group goes

A group goes as near the cable entry as its signals are. The measure is
the number of hops from the entry over the sheet's nets: a part an outside
cable lands on is 0; a part sharing a signal net with one is 1; and so on.
Two kinds of net are not followed. Supply rails (the classes `dc24v`,
`dc0v` and `pe`) reach every part and so say nothing about where one goes;
joins made by mounting (power contacts, bridges) are inside a group, not
between groups. Wires are not followed either, because the pass runs before
there are any: a net is the logical one the sheet states. On the relay
cabinet:

| Hops from the entry | Parts |
|---|---|
| 0 | X0, X2, X3 (field cables land on them), G1 (mains lands on it directly) |
| 1 | K2 (reads X2), KA1 to KA4 (switch X3) |
| 2 | K3 (drives the relays' coils) |
| only on supply rails | F1, X1, K1, K4 |

A group takes its nearest member's distance, so the EtherCAT row is 1, for
K2. Rails are filled from the entry side outward in that order; a group on
supply rails only goes farthest, where it is equally near everything it
feeds. This is a measure, not a judgement: it uses the records, and an
author who disagrees for one group states a `Rail` or pins it.

What hops cannot see is heat. G1 is 0 hops, so it lands by the entry,
where a 120 W supply would heat everything above it. That a supply needs
free space above it is a datasheet fact (its installation clearance), so it
belongs on its part, and a solver that keeps clearances will not put
anything into it. Neither is sourced yet.

## How a layout crate grows

The tiers above are where the solver can go, not the order to build it in.
A rule written into a solver before anyone has laid out real cabinets with
it is a guess, and the prototype shows how a guess fails: hop order packs
well and wires worse than a person's order did. So the crate grows the way
its rules are learned:

1. **Explicit.** v0 builds exactly what is described, and reports what is
   not. This is the whole of the first build.
2. **A skill.** Cabinets are laid out in conversation: the author says how
   the parts should go, Claude writes the constraints, builds, and reports
   plate area, wire length and findings, and the two iterate. Every rule
   the author gives is written into the skill with its reason and the
   cabinet it came from: "the supply goes at the top, because it heats
   what is above it"; "field strips go by the gland plate"; "leave a fifth
   of every rail free".
3. **Codified.** A rule that has held across cabinets moves into
   `pf-cabinet` as a default, with the reason as its doc. The constraint
   it replaces becomes optional; a sheet that states it anyway still wins.
   Hop order, separation by class, clearances and the cost weights are the
   candidates this design already sees, and each waits for the skill to
   confirm or replace it.

This is how any assembly crate is meant to grow: the harness crate's
formboard is at step 1 today, and a crate for racks or boards would start
there too.

## The prototype

The prototype is a look ahead at step 3, not a plan to build it now: it
asks whether the rules this design can already see would produce anything
sensible. A greedy v1 was written as a throwaway script (not in the
repository). It
takes the groups and the hop order above, fills rails from the entry
outward, next-fit, at each plate width from 200 to 800 mm, with a duct
above each rail, 10 mm clearances and a bracket at both ends of each group.
Each result was written as a layout file and built by `pf`, so the wire
lengths are `pf-cabinet`'s own estimates of the wires `pf-wiring` derived
for that layout.

| Plate | Rails | Plate area | Wire |
|---|---|---|---|
| authored by hand, 400 × 520 | 3 | 208 000 mm² | 7513 mm |
| 200 × 615 | 4 | 122 900 mm² | 9690 mm |
| 300 × 390 | 2 | 117 000 mm² | 7109 mm |
| 400 × 339 | 2 | 135 400 mm² | 6728 mm |
| 600 × 230 | 1 | 138 000 mm² | 8221 mm |

An earlier run of the same script took a group order written by hand
(supply, then control, then field, top to bottom); on the 300 mm plate it
needed three rails, 143 600 mm², and 5837 mm of wire.

Every candidate builds with no failing check. Every one is `panel-fit`
insufficient, for K4's missing height.

## Findings

- **The middle tier already beats the hand layout.** With the order derived
  from hops, the 300 mm plate has 44 % less area and 5 % less wire than the
  one authored by hand, and nothing in it is clever or stated by hand
  except the bus order.
- **Derived order packs; it does not minimise wire.** The hand order on the
  same width wired 18 % shorter, on a larger plate. Hops put each group
  near what it reads, but not near what supplies it, and supply wires are
  most of the wire. Closing that gap is what an optimising tier is for, and
  it starts from the derived layout.
- **The length estimate is the objective, and it is wrong in a way an
  optimiser would exploit.** In the run with the hand order, a single
  600 mm rail had the least wire of every candidate, 4569 mm, only because
  `wire-length` runs a wire straight along a rail its two ends share. In a cabinet a wire between two blocks on one rail goes up into
  the duct and back down unless the blocks are neighbours. v2 would put
  everything on one long rail. The estimate has to go through the duct
  before anything minimises it: straight only between adjacent points.
- **Area and wire disagree, so the cost needs weights.** The smallest plate
  is 300 × 390 and the shortest wiring is 400 × 339; which one is "most
  efficient" is not in the design. It is a project's call, stated once in
  the policy, and nothing here can choose it.
- **A plate is not any size.** The prototype stepped 100 mm; real mounting
  plates come in an enclosure family's sizes, and the policy has to name
  that family (`plates`). None is sourced.
- **What the solver must not place is already said.** Bridges sit in their
  blocks (`on`), accessories belong to their family, the end cap closes a
  bus. No new record was needed to keep the solver from putting a bridge on
  a rail.
- **A missing dimension stays visible.** K4's height is unknown in every
  candidate, and every candidate says so instead of assuming one.

## Records

```jsonc
{"path": "plant/CAB-RL", "kind": "module",
 "aspects": {
   "assembly": {"kind": "cabinet", "name": "CAB-RL"},
   "wiring": {...},
   "layout": {"rail": {...part...}, "duct": {...}, "end": {...}, "plates": [...],
              "gap": {"value": 10, "unit": "mm"}, "spare": 0.2,
              "clearance": {"value": 10, "unit": "mm"}},
   "requirements": [
     {"check": "row", "at": ["plant/CAB-RL/K1", "plant/CAB-RL/K2", "plant/CAB-RL/K3", "plant/CAB-RL/K4"]}]}}
```

The arrangement in `derived.arrangements` gains `source` per rail and per
placement, `pinned` or `solved`, and the tier that solved it.

## What the design had to contain

The parts' dimensions, which it has; which points share a net and which are
on the cabinet's io, which it has; the classes on the supply nets, which it
has; one `Row` for the bus order; the side cables come in from; and a
policy. The layout file becomes optional.

## Verdict

Nothing in the kernel. Outside it:

- std gains `LayoutPolicy`, and `Panel`, `Rail`, `Row`, `Group`, `Gap`,
  `Apart` and `Plate` as requirements.
- The cable entry is a fact on the enclosure's part, stated on the cabinet
  until an enclosure is sourced.
- `pf-cabinet` gains a place pass with tiers, run before `pf-wiring`
  realizes, and implements the layout requirements as checks on any layout.
- The layout file becomes pins and a lock; its format does not change.
- The wire length estimate goes through the duct between non-adjacent
  points, before any tier minimises it.
- Library types gain their accessories and, where a datasheet states one,
  their clearances.

**Built, 14 Nov:** v0, as `Panel`, `Rail`, `Row`, `Gap` and `LayoutPolicy`
in std `layout.star` and `pf-cabinet`'s `solve`. The relay cabinet has no
layout file any more; its sheet states its panel, and every one of its 41
parts sits where the hand-drawn file had it along its rail, with the rails
at 115, 280 and 407 mm as predicted above. `Group`, `Apart`, the cable
entry and spare per row wait for the skill to ask for them.

Build v0 first, and only v0: the layout as described, with every
position, spacing, duct and bracket derived and nothing chosen. Then a
skill, and the rules it proves move into the solver one at a time. The
prototype shows the derived rules are worth having eventually, on this
cabinet a smaller plate than the hand layout from one stated row, and also
that they are not yet as good as a person's order.

## Open

| | Question | Where |
|---|---|---|
| 1 | The cost: how plate area, wire length, duct fill, spare rail and separation trade against each other. The design cannot choose; the project states it in the policy. | yours; on the status board as "what is most efficient" |
| 2 | Plate sizes: which enclosure family, sourced like the parts, with its mounting plate dimensions. | a library entry, rittal.star or similar |
| 3 | A pinned rail in the file: is its list closed, or may the solver add to its end? Closed is simpler and is what every file today means. | v0 |
| 4 | Surfaces: the door, the sides and the gland plate are plates too, with their own parts (pushbuttons, lamps, glands) and their own constraints. One solver, several surfaces. | after v1, with a door example |
| 5 | Separation by class: is `Apart` stated, or derived from the classes on each group (`ac-*` against `dc*`) with a distance the policy gives? | v1 |
| 6 | Clearances and accessories as type data: the QUINT4's installation distances and the PT family's end cover. | the libraries |
| 7 | Where a constraint is unmet in a pinned layout: a fail on the requirement, as for any requirement, or a refusal to build. A fail, by the rule that checks never stop a build. | v0 |
