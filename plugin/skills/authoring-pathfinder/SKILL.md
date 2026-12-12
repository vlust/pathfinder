---
name: authoring-pathfinder
description: How a Pathfinder sheet is written. Use before you write, change or review any design sheet (a .star file for a system, cabinet, harness or module, in examples/ or in a project).
---

# Writing a Pathfinder sheet

A sheet is two files. The schematic, `cabinet.star`, makes the parts that
have ports and the nets, and puts every port on its net. The layout sheet
beside it, `cabinet.layout.star`, says how that is built: the conductors,
cables and tubes, the terminations, the `Panel`, the policies, what the
outside reaches and the kind call. It runs in the schematic's scope, so
every name the schematic binds is a value there.

Write a sheet from these rules, the library and the checks, not from an
example. `pf library find` gives a part's type and the line that loads it
(finding-parts); `pf library show Panel` gives a call of `@pf` with its
arguments and examples, so its source need not be read; `pf check` says
what the sheet still lacks, at its line, and a finding says what to change.
A cabinet's layout sheet has a skill of its own, laying-out-cabinets.
`pf` is Pathfinder's command; in its repository, `pathfinder/run`. The
repository's `examples/` (beside `pathfinder/`, not in it) are explorations
of the language, named below only where a rule came from; do not copy them.

A sheet is read far more often than it is written: by the person checking the
cabinet, in a diff, and by the next agent. Write for that reader. Fewer
characters is not a goal.

## The rules

Each rule is the owner's, with its reason and where it came from.

### 1. Every part is written out

One part is one call on its own line, assigned to a variable when anything
else refers to it. A design sheet has no loop, no comprehension and no helper
function that creates parts.

```python
x1_p1 = PT_2_5("X1.P1", p1 = fused, purpose = "+24 V distribution")
x1_p2 = PT_2_5("X1.P2", purpose = "+24 V distribution")
x1_p3 = PT_2_5("X1.P3", purpose = "+24 V distribution")
```

**Why:** what is in the cabinet can be read without running the code, and a
diff shows it: one added terminal is one added line, not a changed `range(6)`.
The cost is a few more lines.
**From:** `examples/explicit-panel`, 15 Nov 2026. `examples/stand-1` and
`examples/stand-1-configurable` are the pair: the explicit sheet first, its
abstraction second.

### 2. A module has a job

Make a module only for something that does one job you can name and that you
would fit again as a whole: a relay output channel, the supply and fuse group
of a cabinet type. Its io is the interface of that job. Parts that only happen
to repeat are not a module; write them out.

**Why:** a module hides parts behind a name, so the name has to be worth
trusting. A grouping made to save lines has to be opened and read anyway.
**From:** the owner, on seeing `explicit-panel`, 15 Nov 2026.

### 3. State what is special, the rule fills in the rest

- A layout is described in values, `Panel(Rail(Row(...)))`, never in
  coordinates. The assembly crate derives every millimetre.
- Conductors come from the wiring policy, sized and coloured by the class
  of their net: `gauge = {AcL: mm2(1.5), Pe: mm2(1.5)}, default_gauge =
  mm2(0.75)`. A net its class does not size well, a fused branch, is given
  once, `Wired(psu_p, gauge = mm2(1.5))`. A conductor that has to be a
  particular way is stated in the layout sheet (rule 7), and the policy
  wires the rest of its net around it: `HookupWire("W1", f1.p2, x1_p1.p1,
  gauge = mm2(1.5), colour = RD)` feeds the +24 V distribution, and every
  other wire on that net is derived. A net that reaches a connector's face,
  an M12 socket in the enclosure's wall, is wired the same way to the
  connector's other side; what plugs into the face is a cord the sheet
  states.
- What a sheet states always wins over what a rule would choose.
- Do not bend a policy, and do not make a module, to get one exception.

**Why:** the sheet then holds only decisions someone made, and everything else
can be recomputed when a rule gets better.
**From:** the owner's design for assembly crates, and the wiring policy
discussion of 15 Nov 2026.

### 4. Values, not names in strings

Refer to a part, a port or a net by its value: `p1 = x1_p1.bridge`,
`Row(x0_l, x0_n, x0_pe)`. A string that names something defined elsewhere is
a gap in the authoring API; say so instead of working around it.

The same holds for what a part is. A quantity is written in the unit an
engineer says it in, and a tolerance is its own value; a choice a library
offers is a name it exports; a manufacturer's part is a type of a library,
called by its part number, and a sheet never states an mpn:

```python
r1 = Resistor("R1", value = kohm(14.7), tolerance = percent(1), package = CHIP_0603, p1 = ilim1, p2 = ground)
tp1 = TestPoint("TP1", shape = RoundPad(mm(1.5)), p1 = bus)
d1 = SMBJ36A("D1", a = gnd, k = fused)
```

Where the part is not chosen yet, the line calls the generic with the
ports it wires, `Contactor3("K1", l1 = ..., A1 = coil, A2 = zero)`: it
builds, and the part is billed and reported as not chosen until a library's
type under it takes its place on the same line. A call passes exactly its
ports, the values the type leaves open and its settings, as `pf library
show <type>` lists them under `takes`; a value the part states itself is no
parameter, and the build says so at the line.

A string in a sheet is a name being given, a purpose, a tag or a
docstring; `a_sheet_names_nothing_in_a_string` holds `examples/methalox` and
`examples/explicit-panel` to it.

**Why:** a value is checked where it is written and the error points at the
sheet line; a string fails late or not at all.
**From:** `CLAUDE.md`.

### 5. Only a sheet puts a port on a net

State every port a net has. A bridge, a jumper or a part's own metal joins
ports, but it does not put them on a net: a block bridged to the +24 V rail
and given nothing is on no net, and the wiring policy lands no conductor on
it. A type offers a parameter for each port, a parameter that puts one net
on several ports where they are interchangeable, or both; give a port through
one of them, never both:

```python
x1_p2 = PT_2_5("X1.P2", p = fused, purpose = "+24 V distribution")
x2_1 = PT_2_5("X2.1", p1 = in1.feed, p2 = fused, purpose = "switch 1 feed")
```

Ports a part's type joins by mounting, its `construction` (a bus
terminal's power contacts, a pin busbar's pins, a gland plate's stud), go
on the net they carry like any other, beside the ports conductors land on:
`pc_24v = p24` on the coupler and every terminal after it, where the
supply's +24 V is `p24` too. Mounting joins them where their parts stand
side by side on one rail, the part's own nets join them to its wired pins,
and the policy derives conductors only for what is still apart. Never
invent a net for them. Where mounting cannot join them (a part with no
port on the net stands between), the finding names both and what stands
there: stand them side by side, or a conductor joins them.

**Why:** the policy realises the net the sheet states and never adds a port
to it. In a schematic tool, a part whose pins are one node still needs each
of them stated as connected or not; a parameter over several ports is how a
library lets one argument say so.
**From:** the owner, on the spare clamps of `explicit-panel`'s distribution
blocks, 17 Nov 2026.

### 6. The schematic connects, with nets and nothing else

The schematic connects things only by passing a net where one is wanted:
into a component's port, an io, a child module's parameter or an interface
field. Every port takes one value, the net it is on, or `NotConnected()`
for a port left open on purpose.

```python
fused = Dc24("+24V-F")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")
x2_1 = PT_2_5("X2.1", p1 = in1.feed, p2 = fused, purpose = "switch 1 feed")
```

- So the schematic alone is the net list: which ports are one node is read
  off it, and nothing in the layout sheet changes it.
- As in Zener, the parent makes the nets and passes them to every child on
  them; nothing is read off a child (no `cab.analog`). A module's `io` is a
  type, `io(Net)`, `io(Field)`, `io(Line)`. An io the parent does not pass
  stops the build at the module's line, unless the io is `optional`; a
  sheet built on its own gets a net for every io.
- Each parameter takes one value, never a list. A splice is a part with a
  port for each end, joined by its own net, as a terminal is.
- A conductor, a cable, a tube, a termination, a `Panel`, a policy or a
  kind call in a schematic stops the build at its line and names the layout
  sheet it belongs in.
- For a connector shared across sheets, name the interface fields after
  the cavities. Use `A` for cavity A and `pin1` for cavity 1. Document what
  each carries next to the declaration, such as
  `TankAtBox = interface(A = Net, B = Net, ...)`. Pass the same instance
  to both connectors with `face = lox`. Each sheet assigns the circuit at
  the back, as in `backA = w1.c1` on the harness and `backA = board.p_p`
  in the box. The schematic draws a whole point-to-point electrical
  interface between modules as one line. Click the line to see each pin.
  The harness sheet always shows the individual conductors.

**Why:** "The schematic should be able to create the full net list." With
one way to connect, a net is read in one file, and a connection made by
building something cannot disagree with the nets.
**From:** the owner, 7 Dec 2026, issue 61. It replaces the conductors and
terminations passed into ports of issue 39 (step 5).

### 7. A conductor and a termination are statements of the layout sheet

The layout sheet connects nothing. It says how each net the schematic made
is built, by naming the ports it joins:

```python
HookupWire("W1", f1.p2, x1_p1.p1, gauge = mm2(1.5), colour = RD)
TwoCore05("W101", length = mm(2500), a1 = tt.p, a2 = tt.n, b1 = jb.x2.t7.b, b2 = jb.x2.t8.b)
Tube("L-001", gn2.port, hv.a, length = mm(1500), pn = bar(250))
```

- A conductor or a tube names the port each end lands on; both are on one
  net, and two ports on two nets stop the build at the line. A parameter
  over several ports, `x1_p1.p`, lands the end on the first free one.
- Every cable is a cable type from a library, generic ones too
  (`TwoCore05`, `din_cable(n)` where the count is configuration): the
  library numbers and colours its conductors, the sheet never does. It
  names each conductor's ends by side, `a1 = tt.p, b1 = jb.x2.t7.b`, since a
  cable cannot be turned round conductor by conductor.
- A cable's end is a value: `w1.b1` where the sheet knows the conductor,
  `w1.b[number]` where its configuration names it. A name the cable type
  does not have stops the build at that line. Never build an end's name
  from a string (`getattr(w1, "b" + number)`): the owner chose the lookup by
  value on pull request 40, 18 Nov 2026.
- An end that names no port is free: a lead. `expose(w1)` sends a harness's
  leads out, and the layout sheet above says where each lands,
  `land(harness.w1.b1, jb.x2.t1.a)`. `NotConnected(w1.bS)` says an end is
  free on purpose, a screen cut back, where the other end lands. A core
  that lands at neither end is a spare: leave it out of the cable's call,
  with no `NotConnected`, and the cable's record lists it. A core landed at
  one end only is a finding until the layout sheet lands the other or
  says `NotConnected(w1.b5)` of it.
- What goes on an end is the business of the port it lands on, and its type
  says which of three kinds it is. With no landing, the port takes a net
  only, as a mating face does, and a conductor named there stops the build.
  With `Landing(contact = ...)`, the connector brings its own contact: name
  the port alone, and the contact goes on the end and on the connector's
  bill. With `Landing(forms = [...])`, the port puts on the first form that
  takes the conductor, `Form(FERRULES, stranding = "fine")` before
  `Form(Bare, stranding = "fine")`, in the order its library states.
- So name the port, and state a termination only where the component
  cannot know it (a generic part whose landing states no form, a lead that
  lands nowhere yet) or to choose differently. A termination is stated on
  the port the end lands on: as the conductor's end,
  `HookupWire("W2", FERRULE_075(x2.back1), k1.in1)`; for two conductors in
  one sleeve, `us = TWIN_FERRULE_05(k1.us_p)` given as the end of each; on
  a port alone, `FERRULE_05(x2.back1)`, to finish whatever the policy
  derives there; on a lead, `FERRULE_05(w1.b1)`. No assembly says how an
  end is finished: a wiring policy steers which conductors are derived and
  nothing else.
- Nothing forces a level: a net with no conductor is left to the crate, and
  the crate says what it could not derive. A strategy is built as stated:
  a star feeds every group from its hub and never one group from another,
  a chain runs group to group in path order. A net whose shape lands more
  ends on a group than it has free points is one finding for the whole
  net, in the first pass: for the hub, and for every other group short,
  the ends that land there, the free points it has and how many more it
  needs; that many more there settles it. Where it hints a termination
  (`K3:L1 takes 2 conductors as ferrule`), stating it lands two; a block
  more names how much rail it takes.

**Why:** "I don't want to be able to even try connecting components in a
layout file." A conductor "is a net with conductor attributes", and "a
cable is a component, it has an input and output side", since it cannot be
turned round. "The termination is always just an attribute of the
connection point", and "for many connectors actually i want to just state
the conductor because the pin type is defiend by the connector": "a
component can accept either terminations, conductors and nets, or just
conductors and nets or simply only nets". A generic part is "the same
category as a mating face", since nothing can be said about how a conductor
ends on it.
**From:** the owner, 7 Dec 2026, issue 61; the cable, termination and
landing rules from 17 and 18 Nov 2026, issue 39 (step 5, feature 7) and
pull request 40.

### 8. A job on the sheet is a function; a module is a job fitted again, or too big to frame

A sheet that does more than one job frames each with a `Function`, where an
engineer would draw a boundary on the schematic: the incoming supply, the
400 V distribution, the control supply, the I/O station, the interface
relays. The parts stay written out on the sheet
(rule 1); the function names them and says in its `doc` what the job is and
how it is done.

```python
Function("24 V control supply", g1, f10, x6_1, x6_2, x6_3, x6_4, x6_j, x6_k,
    doc = """G1 makes 24 V from F1's 230 V; F10 protects four branches on
    their own; 0 V is shared out on X6.""")
```

The schematic draws each function as a frame. No wire crosses a frame: one
that leaves it ends at a flag that names the net and the functions it
continues in. The top level then reads as the framed functions and the few
modules beside them.

A job becomes a module for one of two reasons:

- It is there more than once, or would be fitted again as a whole (rule 2):
  `MotorFeeder(name = "M1", ...)` and `MotorFeeder(name = "M2", ...)`, one
  sheet whose parts keep their names in each, `M1/Q1` and `M2/Q1`.
- It is too large to read inside a frame, even used once: a field terminal
  strip of dozens of blocks, `FieldTerminals(name = "FIELD", ...)`. Its
  interface reads as the job's two sides, the field's signals out and the
  cards' in, and the sheet shows one box where the frame showed a wall of
  blocks.

Any other job that is on this sheet once is a function, not a module.

A module is one of two things to the layout above it:

- A plain module, a schematic with no layout sheet, is transparent. The
  layout sheet above reaches its parts as values, `m1.q1`, places them in
  its `Panel`, `Row(x1, x2, m1.q1)`, and wires them with the rest of the
  assembly: wire numbers are unique per assembly, so `M1` and `M2` never
  both have a `W1`.
- A module with its own layout sheet is a sub-assembly, built and placed
  whole: a cabinet, a harness, a junction box. Its kind call says so. The
  layout above reaches only what its layout sheet exposes: parts,
  `expose(x0_l, x2_1)`; a group of ports, `expose(X1.face)`; one port,
  `expose(fuse.p1)`; a cable's leads, `expose(w1)`; a module, `expose(cab,
  skid)`. Expose the parts or ports the outside lands on, never a net.
- A field cable that leaves the cabinet is one statement: `expose(w2)`.
  Its far ends are the outside's: the cabinet reports nothing per core
  there, and still checks its own side (the gland, the landing on its
  terminals, the cable's part), whether the nets it carries out are io or
  not: a cabinet sheet needs nothing more. A plant sheet that lands a far
  end, `land(cab.w2.b1, m1.back1)`, needs that end's net to be an io of
  the cabinet's schematic, `m1_u = io(AcL)`, passed the plant's net; one
  that is not is an error at the `land` line, naming the end, its net and
  what the cabinet's schematic declares.

A job that is fitted again is a plain module unless it is also one
physical unit. A motor feeder is a function: its switchgear stands with the
switchgear and its motor terminals with everything else that leaves the
cabinet, so the cabinet's layout sheet places its parts, `Row(m1.q1, m1.k1,
m2.q1, m2.k1)`, and states its repeated wires with a `def` called once per
feeder. Make a sub-assembly only where the job and the unit are the same
thing, a terminal strip: it states `Strip(...)` and is placed whole,
`Row(x3)`. Where every part of the unit is landed on from outside, name them
once, `expose(Strip(t1, t2, t3))`. Its blocks read as terminals of
the strip on the plate and in the tables, `X3:1`.

A library may ship modules for circuits a cabinet needs again and again:
load one, `load("@pf-library/modules.star", "DolFeeder")`, and call it like
your own, `DolFeeder(name = "M1", current = A(1.9), ...)`; `pf library show
DolFeeder` lists what it takes (finding-parts, rule 0). It is a plain
module: the layout sheet places and wires its parts, `m1.q1`. A part you
choose for it is a value, `starter = MS132_4_0`, which it checks.

A module may be given one net at several of its io: a strip made from a
count is given the feed net once for every block on it. The module does not
know which of its io are joined, and what joins those blocks in metal, a
jumper bar, is still a part someone states.

**Why:** split into one module per block, a cabinet's top level
was "a big blob of a lot of wires" between eight boxes, and every block
needed its own interface types and boundary nets. The board schematic,
framed by functions, reads well; framed the same way, so does the cabinet.
Framed too, its 58 field terminal blocks were most of the sheet: "Let's fold
the field terminals into a module since it's huge." On the layout: "Layout
owned per module is not right for me", "I can just create a subassembly to
reuse it", and of what an assembly shows the outside, "I would want to
expose components or ports there and not nets." That cabinet's
feeder was first one unit on a rail, which put each motor's terminals on the top
rail beside its contactor, away from the other field terminals. The owner:
"fitting it into the cabinet is its own layout task, and very rarely
correlates to the functional blocks. subassemblies only if they heavily
correlate."
**From:** the owner's direction for a real cabinet, 7 Dec 2026; the layout of modules, 7 Dec 2026, issue 61; the feeder
as a plain module, 8 Dec 2026, issue 64.

### 9. An Ethernet connection is a link and one cord

A part's Ethernet ports are jacks its type states, `Jack("X1", face =
RJ45)`. The schematic puts two of them on a link, `bus = Link("BUS")`; the
layout sheet plugs a cord type from a library into both, `ZK1090_9191("WE1",
k1.x2, x12.inside)`, and leaves its length to the cabinet, which buys the
shortest length that covers the run. Outside a cabinet, state the length.
Never declare the eight conductors of an RJ45, and never wire one.

**Why:** an Ethernet link is a plugged cable between two RJ45 or M12 faces,
not eight wires; the build checks the faces mate, a jack takes one cord and
a link joins two jacks.
**From:** the owner's Ethernet task, 9 Dec 2026; `examples/methalox/station`
states both kinds of cord.

### 10. A schematic is built from blocks a reader can follow

Every part of a sheet stands in a block: a `Function` frame, or a module
whose own sheet is one. Each block is one circuit a reader can follow
inside its frame, the supply, an input's loop, the door, small enough to
read whole. A cable the layout sheet states and a jumper bar nobody names
stand in the block of the parts they join; name the jumper bar where it
belongs to another. Before you call a design done, render it and read the
picture of every block, `<scope>/schematic-electrical/<block>.png`, as
the person checking it would.

**Why:** a cabinet's whole sheet fitted into one picture, about a hundred
parts, could not be read, even cropped. The blocks are how a schematic says
how the system works, so each is drawn alone at a scale that reads.
**From:** agents designing control cabinets, 10 Dec 2026.

### 11. Earthing is stated, never worked around

A circuit bonded to earth keeps its own net: the schematic puts a part that
opens between them on both and states the bond, `x9 = TopJobS_2002_1671("X9",
p1 = zero_v, p2 = pe)` and `Bond(zero_v, pe, via = x9)`, once per circuit.
A rail that PE blocks stand on states its potential in the layout sheet,
`Rail(..., potential = pe)`; a block's foot is given no net. The enclosure
is a component the schematic puts its earth studs on PE with, `a1 =
AX_1058_000("A1", body = pe, door = pe, ...)`, placed by `Enclosure(a1)`,
and an earth strap is a conductor the layout sheet states between two studs.

**Why:** a 0 V and a PE on one node lose their classes and colours, a net
shared by every foot joins rails that are not joined, and an enclosure that
is only a part has no stud for the `exposed` check to find.
**From:** agents designing control cabinets, and the owner's direction for
earthing, 10 Dec 2026.

## The shape of the two sheets

Top to bottom. The schematic, `<sheet>.star`:

1. A docstring that says what this sheet is. The viewer shows it.
2. The loads, then the sheet's io.
3. The nets, named.
4. The parts, grouped by the job they do, with one comment line per group;
   a module (rule 8) among them.
5. The functions that frame the jobs (rule 8).

The layout sheet, `<sheet>.layout.star`, with none for a plain module:

1. A docstring that says how the sheet is built. The viewer shows it.
2. The loads.
3. The policies (layout, wiring).
4. The conductors, cables, tubes and cords it states, each between the ports it
   joins, with their terminations; then the terminations stated on a port
   alone.
5. What the outside reaches, `expose(...)`, and where the leads of a
   sub-assembly below land, `land(...)`.
6. The `Panel`, which names every part it places, and the enclosure; for a
   rack, its `Elevation` (`@pf/rack.star`), as `examples/rack-19` states it.
7. The kind call (`Cabinet(...)`, `Rack(...)`, `Harness(...)`, `System(...)`), last.

## Mechanical parts

A part with no connectivity is still written out, as rule 1 says, and
nothing about it is a string:

- One fitted to a component, a printed holder or a guard, is
  `Fitted(PART, role = "...", offset = (...), right = ..., up = ...)` in
  that component's `fitted = [...]`, or in its type's for every one. The
  placing is in the frame a `Solid` of the component's own would be placed
  in: x right, y up, z out of its front. It is on the bill with its host,
  and drawn with it.
- One standing on its own, a stand on a shelf, is
  `Mechanical("H1", part = PART)`, placed in a `Stack`, a `Unit` or a `Row`
  as any part is. The electrical checks have nothing to say about it.
- A part made rather than bought states `made = Made("x.scad", process =
  "...")` in its record, and its `solid` is the model made from that
  source, an `.stl` as OpenSCAD writes it. The bill lists it under what is
  made, and a model older than its source is a `made-model` finding: make
  it again. `examples/rack-19` has one of each.
- A door handle that turns a switch on the plate is placed
  `Through(q0, OHYS2AJ)` in the door's `Face`, never in a `Row` and never
  at a position: the handle stands where the switch's shaft meets the door,
  and the shaft is the shortest of the handle's `shafts` the door's
  distance allows. State `shaft = ...` only to pin one on purpose. The
  door's rows flow round it.
- A cable gland is placed `Gland(M20_GLAND, cable = w3)` in the face the
  cable passes, and the build holds the cable's diameter to the gland's
  clamping range.

**Why:** a workshop needs every part, bought or made, and a drawing that
shows where each goes; a part that is only a comment is not on the bill
and not in the drawing. **From:** the owner's printed holders for the rig's
PicoScopes and shunt, 9 Dec 2026. The handle's position and shaft are
derived because the switch's drawing fixes both: a stated one drifts when
the switch moves. **From:** the owner's door handles, 10 Dec 2026.

## Placement hints

A Schematic is arranged by the viewer. When the owner asks for a flow, such
as a P&ID that reads from the supply to the vent, write it in a hint file
beside the sheet, `<sheet>.flow.json`, and not in the sheet:

```json
{"fluidic": {"direction": "right",
  "chains": [["GN2-SUPPLY", "HV-001", "PR-100", "FV-201", "TK-100", "VV-202", "VENT"]]}}
```

- Hints are per domain, since each domain's Schematic is arranged on its own.
- `direction` is `right`, `left`, `down` or `up`; a chain lists parts in
  order; `rows` and `columns` are groups of parts that stand together.
- Name parts as the sheet named them. A name that is not on the sheet stops
  the build at the line; a hint the arranger cannot keep is a `flow-hint`
  finding.
- State order and direction only, never coordinates, and only what someone
  asked for: everything else stays derived. Write no hint file for a sheet
  that reads well without one.

**Why:** the drawing is derived from the sheet, and the file pins only what
someone wants on purpose, as a layout file does for a cabinet. Order and
direction survive a change to the sheet; coordinates would not.
**From:** the owner's request for placement overrides, issue 15 (feature
5), 17 Nov 2026. The system's Layout follows the fluidic hints, because it
stands in the P&ID's arrangement.

## Checking what you wrote

- `pf library` lists the types a project can use. Look there
  before you define a part.
- `pf check <root sheet>` reports errors and findings.
- `pf render <root sheet> -o out/<name>` builds and writes a
  PNG of every view of the design and of each assembly in it, and prints
  their paths (`--scope plant/CAB-1` for one cabinet, `--block "24 V
  supply"` for one block). A schematic is one overview fitted whole, and
  one picture per block at a scale that reads (rule 10). Open every picture
  and look before you call a design done; a clean check does not show a
  drawing. Look for:
  - **schematic**, in each block's picture: labels you cannot read or that
    overlap, lines crossing a symbol, a part standing alone that should be
    wired, a part that belongs in another block;
  - **layout**: a part overlapping a duct, another part or the plate's edge,
    a rail fuller than its length, a part listed as not placed;
  - **3d-front, 3d-iso** (the door drawn open to the left): a part
    standing out of the enclosure, a note that a part has no model or no
    depth. A door part reaching into a plate part with the door closed is
    the `door-clearance` finding.
  Fix what you find, render again, and look again.
- `pf build <root sheet> -o out/<name>`, then send
  `out/<name>/index.html` to the owner.

## Open, not yet confirmed by the owner

- Rule 1 is about design sheets. A library function that makes a type for
  each count, such as a connector with n contacts, may loop: there the loop is
  the definition.

## Changing this file

Add a rule only when the owner gives one, with the reason and the sheet it
came from. Delete a rule that stopped holding. Rules about where parts go in a
cabinet belong to the cabinet's layout skill, laying-out-cabinets, not here.
