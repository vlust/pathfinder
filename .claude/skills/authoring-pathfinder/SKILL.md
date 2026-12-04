---
name: authoring-pathfinder
description: How a Pathfinder sheet is written. Use before you write, change or review any design sheet (a .star file for a system, cabinet, harness or module, in examples/ or in a project).
---

# Writing a Pathfinder sheet

The reference is `examples/explicit-panel`. Read its `cabinet.star` before you
write a sheet, and follow it for anything this file does not cover. The other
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

Where two sheets meet at a connector, what they share is the connector's
face. The interface of that mate lists its cavities: a field is a cavity's
designation, `A`, or `pin1` for cavity 1, and its doc comment says what each
carries: `TankAtBox = interface(A = Net, B = Net, ...)`. Both connectors of
the mate take one instance whole, `face = lox`; what a cavity carries is
said where something lands behind it, `backA = w1.b1` in the harness and
`backA = board.p_p` in the box. An interface with fields named for what they
carry (`p_p`) is for the circuits inside one sheet, never for a mate. The
owner chose this over a separate pinout object on pull request 44, 4 Dec
2026.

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

## The shape of a sheet

As in the reference, top to bottom:

1. A docstring that says what this sheet is. The viewer shows it.
2. The loads, then the sheet's io that are types.
3. The nets, named.
4. The conductors and cables the sheet states, before the parts they are
   passed into.
5. The parts, grouped by where they sit, with one comment line per group.
6. The leads, `x = io(w.b1)` or one interface of them, after the parts
   their other ends are passed into.
7. The policies (layout, wiring).
8. The `Panel`, which names every part it places.
9. The kind call (`Cabinet(...)`, `Harness(...)`, `System(...)`), last.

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
