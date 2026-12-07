---
name: authoring-pathfinder
description: How a Pathfinder sheet is written. Use before you write, change or review any design sheet (a .star file for a system, cabinet, harness or module, in examples/ or in a project).
---

# Writing a Pathfinder sheet

The reference for one sheet is `examples/explicit-panel`: read its
`cabinet.star` before you write a sheet, and follow it for anything this
file does not cover. It is a small cabinet in one sheet; a sheet of more
than one job frames each with a `Function` by rule 8, as
`examples/methalox/vehicle/flight-computer.star` does, and `examples/stand-1`
shows one module used in two places (`strip.star` as X1 and X2).
`examples/relay-cabinet` is closer to a real cabinet, but builds its
distribution rails in a helper loop, which rule 1 forbids. The other
examples are explorations; do not copy their style.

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
- Conductors come from the wiring policy. A conductor that has to be a
  particular way is stated in the sheet, and the policy then leaves that net
  alone. The unit you take over is the whole net: state one conductor on it
  and you state all of them.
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

**Why:** the policy realises the net the sheet states and never adds a port
to it. In a schematic tool, a part whose pins are one node still needs each
of them stated as connected or not; a parameter over several ports is how a
library lets one argument say so.
**From:** the owner, on the spare clamps of `explicit-panel`'s distribution
blocks, 17 Nov 2026.

### 6. One way to connect: pass a value into a port

A sheet connects things only by passing a value where a net is wanted: into
a component's port, an io, a child module's parameter or an interface
field. The value is one of three, each exactly one net underneath, and they
differ only in how much the sheet says:

| You pass | What it is |
|---|---|
| a net, `fused` | ports meant to be one; the crate builds it |
| a conductor, `w2`, or a cable's end, `w1.a3` | one built span of the net, with exactly two ends |
| a termination on an end, `FERRULE_05(w2.a1)` | that end, and what is on it |

```python
w1 = Belden9842("W1", length = mm(5500))
drain = DrainWire("W-D3", length = mm(200))
x1 = MSTB4("X1", face1 = analog.c1, back1 = Bare(w1.a1))
sp3 = CrimpSplice("SP3", a = w1.aS, b = drain)
fill_out = io(FERRULE_05(w1.b1))
```

- A conductor given no net makes its own; given one, `HookupWire("W2",
  fused)`, it is a span of it, and the net may have more ports and more
  conductors.
- Every cable is a cable type from a library, generic ones too
  (`TwoCore05`, `din_cable(n)` where the count is configuration): the
  library numbers and colours its conductors, the sheet never does. A cable
  is given nets as a conductor is: `TwoCore05("W101", c1 = temperature.p,
  c2 = temperature.n)`, and a conductor given none makes its own. Which
  conductor goes where is said once, where its end is passed into a port.
- A cable's end is a value: `w1.a1` where the sheet knows the conductor,
  `w1.a[number]` where its configuration names it. A cable's side gives its
  ends by the names its cable type states, and a name it does not have
  stops the build at that line. Never build an end's name from a string
  (`getattr(w1, "a" + number)`): the owner chose the lookup by value on
  pull request 40, 18 Nov 2026.
- A conductor's two ends are interchangeable: the first place it is passed
  to gets one, the second the other, and a third is an error. A cable's
  ends are on sides, `w.a1` to `w.b4`, because a cable cannot be turned
  round conductor by conductor; pass each end once.
- Each parameter takes one value, never a list. Two ends reach one port
  only as one termination over both, `TWIN_FERRULE_05(w1, w2)`, which is one
  net: two nets the sheet stated are an error. A splice is a part with a
  port for each end, joined by its own net, as a terminal is.
- As in Zener, the parent makes the nets and passes them to every child on
  them; nothing is read off a child (no `cab.analog`). An io the parent
  does not pass stops the build at the module's line, unless the io is
  `optional`; a sheet built on its own gets a net for every io. A module's
  `io` says what of it is on a net from outside: a type, `io(Four)`, a
  lead, `io(w2.b1)`, or an interface whose fields are leads,
  `jb = io(Field(rtd1_p = w1.b1, ...))`. A child's parameter takes
  what a port takes; the end lands on the child's port on that net. Where
  the child's sheet passes that field into several ports, a conductor from
  outside lands on the first it passes it into, and the child's wiring
  policy wires onward from there to the rest: write the strip a field
  arrives on before the parts it feeds.
- An end passed nowhere is free, and a finding says so. `NotConnected(w1.bS)`
  says it is free on purpose, a screen cut back, and the finding goes.
- Nothing forces a level: a net with no conductor is left to the crate, and
  the crate says what it could not derive.

**Why:** "I always connect parts by passing a net to a port of a component.
while passing the net i can also pass a termination." One can connect
"either with nets, conductors or terminations, its just a different level of
specificity". A conductor "is a net with conductor attributes", and "a cable
is a component, it has an input and output side", since it cannot be turned
round. There is no separate verb for terminating, and no `io` that works in
two directions. And on the splice: "it should not be a list", "a splice is
exactly the same as a terminal, its 2 ports connected via an internal net and
it has 2 parameters".
**From:** the owner, 17 and 18 Nov 2026, issue 39 (step 5) and pull request
40.

### 7. Pass the conductor; the port finishes the end

What goes on an end is the business of the component it lands on, and the
type of each port says which of three kinds it is. With no landing, the port
takes a net only, as a mating face does, and a conductor passed there stops
the build. With `Landing(contact = ...)`, the connector brings its own
contact: pass the conductor alone, and the contact goes on the end and on the
connector's bill. With `Landing(forms = [...])`, the port puts on the first
form that takes the conductor, `Form(FERRULES, stranding = "fine")` before
`Form(Bare, stranding = "fine")`, in the order its library states. So pass
the conductor, `back1 = w2.a1`, and state a termination only where the
component cannot know it (a generic part whose landing states no form, a
lead that lands nowhere yet) or to choose differently: `back1 =
FERRULE_075(w2.a1)` wins where the port takes it. A twin ferrule over two
ends, `TWIN_FERRULE_05(w1, w2)`, is one net. In a cabinet, a termination on
the net passed into a port, `back1 = FERRULE_05(valve.out)`, finishes
whatever the policy derives there. No assembly says how an end is finished:
a wiring policy steers which conductors are derived and nothing else.

**Why:** "the termination is always just an attribute of the connection
point". And: "for many connectors actually i want to just state the
conductor because the pin type is defiend by the connector", "all the
changes should be done on component level. a component can accept either
terminations, conductors and nets, or just conductors and nets or simply
only nets". A generic part is "the same category as a mating face", since
nothing can be said about how a conductor ends on it.
**From:** the owner, 17 and 18 Nov 2026, issue 39 (step 5, feature 7).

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

What a module still costs, until the language closes it:

- A `Panel` cannot name a part inside a module, and a module in a `Row`
  has no width, so a module's parts are not placed; a layout file pins every
  rail or none, so it cannot place only them. A cabinet with a module drops
  its `Panel` and pins the whole layout in `<sheet>.layout.json` by path
  (`FIELD/X3.1`, `M1/Q1`): every part is placed and its fit and lengths are
  checked, but the layout is no longer read in the sheet, nothing checks
  the file against a `Panel`, and a renamed part is a stale path.
- A conductor a module states has the same designator in each use, `M1/W21`
  and `M2/W21`, and the parent's derived conductors do not skip it: wire
  numbers are unique per sheet, not across the cabinet.
- Two io of one module cannot be on one net. Where a terminal block inside
  it joins two of them, give each side its own net.

**Why:** split into one module per block, the reference cabinet's top level
was "a big blob of a lot of wires" between eight boxes, and every block
needed its own interface types and boundary nets. The board schematic,
framed by functions, reads well; framed the same way, so does the cabinet.
Framed too, its 58 field terminal blocks were most of the sheet: "Let's fold
the field terminals into a module since it's huge."
**From:** the reference cabinet (`pf-reference-cabinet`), 7 Dec 2026, the
owner's direction.

## The shape of a sheet

As in the reference, top to bottom:

1. A docstring that says what this sheet is. The viewer shows it.
2. The loads, then the sheet's io that are types.
3. The nets, named.
4. The conductors and cables the sheet states, before the parts they are
   passed into.
5. The parts, grouped by the job they do, with one comment line per group;
   a module (rule 8) among them.
6. The leads, `x = io(w.b1)` or one interface of them, after the parts
   their other ends are passed into.
7. The functions that frame the jobs (rule 8).
8. The policies (layout, wiring).
9. The `Panel`, which names every part it places; none where a module's
   parts must be placed, and the layout file instead (rule 8).
10. The kind call (`Cabinet(...)`, `Harness(...)`, `System(...)`), last.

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

- `pathfinder/run library` lists the types a project can use. Look there
  before you define a part.
- `pathfinder/run check <root sheet>` reports errors and findings.
- `pathfinder/run build <root sheet> -o out/<name>`, then send
  `out/<name>/index.html` to the owner.

## Open, not yet confirmed by the owner

- Rule 1 is about design sheets. A library type that is a family by
  definition, such as a connector with n contacts, may loop: there the loop is
  the definition.

## Changing this file

Add a rule only when the owner gives one, with the reason and the sheet it
came from. Delete a rule that stopped holding. Rules about where parts go in a
cabinet belong to the cabinet's layout skill, not here.
