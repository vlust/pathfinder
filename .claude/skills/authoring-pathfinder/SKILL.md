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
**From:** `examples/explicit-panel`, 15 Nov 2026.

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
- Wires come from the wiring policy. A wire that has to be a particular way is
  stated in the sheet, and the policy then leaves that net alone. The unit you
  take over is the whole net: state one wire on it and you state all of them.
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

## The shape of a sheet

As in the reference, top to bottom:

1. A docstring that says what this sheet is. The viewer shows it.
2. The loads, then the sheet's io.
3. The nets, named.
4. The parts, grouped by where they sit, with one comment line per group.
5. The policies (layout, wiring).
6. The `Panel`, which names every part it places.
7. The kind call (`Cabinet(...)`, `Harness(...)`, `System(...)`), last.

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
