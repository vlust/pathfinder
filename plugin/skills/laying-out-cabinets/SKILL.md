---
name: laying-out-cabinets
description: How a cabinet's layout sheet is made by an agent. Use before you write or change a cabinet's layout sheet (a .layout.star with Panel, Enclosure and Cabinet), place parts on rails, the plate, the door or a gland plate, bring field cables in, or work through a cabinet's pf check findings.
---

# Laying out a cabinet

A cabinet's schematic says what is connected; its layout sheet says how the
cabinet is built, in values, and `pf-cabinet` derives every millimetre.
authoring-pathfinder says what the two sheets are and what each statement
means. This skill is the second stage of the cabinet crate: layouts made in
conversation, each rule recorded with its reason. A rule that holds across
real cabinets becomes a default of `pf-cabinet` later.

`pf check` judges a layout; the rules below say how to reach a clean one in
few passes. The owner's measure: "The goal was to only need 2 passes first
pass then seeing what's missing and a last pass."

## Read a call, never the source

Every call of `@pf` is shown with its arguments, its examples and the line
that loads it:

```sh
pf library show Panel        # and Rail, Row, Gap, OnPlate, Duct, Face,
                             # Enclosure, Through, Gland, LayoutPolicy,
                             # WiringPolicy, Star, Chain, Wired, Strip,
                             # Bond, Cabinet, Function
```

`expose`, `land`, `io` and `NotConnected` are the language's own and have
no entry there: authoring-pathfinder, rules 7 and 8, says what each does.

**Why:** in three rounds of cabinet designs the agents read the standard
library's source about four times a run to find what these docstrings say,
`grep "^def "` over a cached copy among them.
**From:** agents designing control cabinets, 10 and 11 Dec 2026.

## The loop

```sh
pf check cabinet.star                  # the schematic alone: it builds, its nets are whole
pf check cabinet.star                  # with policies, Enclosure and a Panel that names every part
pf check cabinet.star                  # with cables, glands, expose: the last pass
pf render cabinet.star -o out/render   # then look at every picture
```

1. Get the schematic to build before the layout sheet exists.
2. Write the policies, the `Enclosure` and a `Panel` that names every part,
   and check. Read the geometry first: `panel`, `panel-fit`, `rail-fill`,
   `door-handle`, `door-clearance`. A part that moves takes its wire and
   lead lengths with it, so nothing else is settled before these are.
3. State the field cables, their glands and what the outside reaches, and
   check: `gland`, `conductor-length`, `exposed`, and the nets short of
   points (rule 6).
4. Render and look (rule 9).

A project states one `LayoutPolicy` and one `WiringPolicy`, in the layout
sheet or in a file its sheets load. They name real parts, the rail, the
duct, the end bracket and the conductor, so neither `@pf` nor a parts
library ships one.

## The rules

### 1. The plate is laid out for the cabinet, not by function

A rail holds what stands together in the workshop, not what a `Function`
frames: switchgear with switchgear, and everything a field cable lands on
together on the rail nearest the face those cables enter. A plain module's
parts are placed one by one where they belong, `Row(m1.q1, m1.k1, m2.q1,
m2.k1)`, its motor terminals with the other field terminals.

**Why:** "fitting it into the cabinet is its own layout task, and very rarely
correlates to the functional blocks."
**From:** the owner, 8 Dec 2026, issue 64.

### 2. Where the stack is too tall, state the ducts

The policy runs a duct above every rail and band and below the last. Five
rails are six ducts, and the `panel` finding then says the stack is taller
than the plate and lists every band's height. State the ducts in the
`Panel` instead, each where it serves the rail above and the rail below:

```python
Panel(
    Duct(CD_40X60), Rail(Row(q0, f1, f2)),
    Duct(CD_40X60), Rail(Row(g1, f10)), Rail(Row(a10, a11, a12)),
    Duct(CD_40X60), Rail(Row(x1, x2), potential = pe),
    Duct(CD_40X60))
```

Leave no rail without a duct on one side of it: its wires have nowhere to
run. The lowest rail needs none below it where its cables come straight up
from the gland plate. Only when the stated ducts still do not fit, take the
next enclosure.

**Why:** with the policy's ducts, five rails came to 831 mm on a 775 mm
plate; they fitted once the ducts were stated, with none below the field
terminals. Another cabinet stood three rails in a row, the middle one with
no duct on either side, and its check was clean.
**From:** agents designing control cabinets, 11 Dec 2026.

### 3. A part with fixed leads decides where its terminals stand

A panel connector with 0.2 m wires or a 0.5 m cable reaches only that far
from its wall. Before you choose one, measure the run: place the terminals
its leads land on on the rail nearest that face, check, and read
`conductor-length`. Where no rail is near enough, bring the signal in on a
cordset through a gland (rule 5) instead.

**Why:** the leads failed by 150 to 330 mm in one cabinet and held another
up until its I/O rail moved to the bottom; in both it showed only after the
whole panel and enclosure were placed, and one sheet was rewritten for it.
**From:** agents designing control cabinets, 11 Dec 2026.

### 4. A handle's shaft is chosen by the door's distance; change the distance

`Through(q0, HANDLE)` in the door's `Face` places the handle and takes the
shortest of its `shafts` the distance allows. Where `door-handle` says none
fits, it says by how much. Change what sets the distance, the rail's depth
(a 35 x 15 rail lifts the switch 7.5 mm), the switch, or the enclosure's
depth. Pin `shaft = ...` only to choose among shafts that fit, and use a
shaft cut to length only where the library has one, with its maker's word
that it may be cut.

**Why:** in three cabinets no stock shaft fitted, and each agent took a
different way out: a deeper rail, a cut shaft, another maker's switch.
**From:** agents designing control cabinets, 11 Dec 2026; the derived
handle, the owner's door handles, 10 Dec 2026.

### 5. A field cable is a library cable, through a gland, exposed whole

```python
w11 = H07RN_F_4G2_5("W11", a1 = m1.x1_u.p1, a2 = m1.x1_v.p1, a3 = m1.x1_w.p1, a4 = m1.x1_pe.p1)
expose(w11, x40.outside)
Enclosure(a1, bottom = Face(Row(Gland(SKINTOP_ST_M32, w11), x40)))
```

- Take a cable type that states its `diameter`. A generic cable states
  none, and its `gland` finding cannot conclude.
- `expose(w11)` is the whole statement for a cable that leaves the cabinet
  (authoring-pathfinder, rule 8). Do not expose its terminals one by one
  and leave the cable out: the gland is then not checked and the cable is
  not on the bill.
- What the outside plugs into instead, a feedthrough's outer jack or a
  panel connector's face, is exposed as that port, `expose(x40.outside)`,
  and its net is an io of the schematic: `scada_field = io(Link)`, given to
  the part as `outside = scada_field`. The error names the port and the net
  where the io is missing.
- A gland goes in an `Enclosure`'s `Face`, never in the `Panel`.

**Why:** a cabinet that exposed its field terminals singly had one gland
checked where the same cabinet with its cables stated had eleven, and
needed 23 io for it. Every cabinet of the round met the io error once.
**From:** agents designing control cabinets, 11 Dec 2026.

### 6. A net with more ends than points gets a jumpered group

A star lands every end of a net on its hub, one group of joined points.
Where the hub is short, the net is one finding that says how many more
points it needs there; give it that many, as blocks joined by a jumper bar.
Each block states its jumper slot on the net, and the bar is a part whose
legs are on it:

```python
x3_1 = TopJobS_2002_1401("X3.1", p = p24, jumper = p24)
x3_2 = TopJobS_2002_1401("X3.2", p = p24, jumper = p24)
x3_j = TopJobS_2002_402("X3.J", p1 = p24, p2 = p24)
```

The blocks stand next to each other in one `Row`, the bar with them. A
block given `p = p24` alone leaves its slot on no net: the bar then joins
nothing, and the finding names the bar, not the block. Blocks on the net
that no bar joins to the hub are other groups, each fed by its own
conductor from the hub.

**Why:** both ways of getting this wrong build without an error, and three
cabinets spent several passes on it.
**From:** agents designing control cabinets, 11 Dec 2026; the strategy
built as stated, the owner, 11 Dec 2026.

### 7. An earth conductor to a stud is stated, in the size the stud takes

The policy sizes PE by its class, and an enclosure's stud or a
transformer's lug may take another size. State those conductors in the
layout sheet, `HookupWire("W91", a1.plate, x10_pe1.p1, gauge = mm2(4),
colour = GNYE)`, and the door's strap between its two studs, `a1.door` and
`a1.body`. The rest of earthing
is authoring-pathfinder, rule 11.

**Why:** a policy's 2.5 mm² PE fitted neither the enclosure's 4 to 6 mm²
lug nor the transformer's.
**From:** agents designing control cabinets, 11 Dec 2026.

### 8. A face's rows are counted as seen from outside

A `Face` lists its rows from the top and each row from the left, seen from
outside. On the bottom that puts the first row nearest the door and the
last nearest the plate: the row of glands whose cables land on the plate's
lowest rail is the last one.

**Why:** an agent learnt the order only from the 3D view, after placing 30
connectors.
**From:** agents designing control cabinets, 11 Dec 2026.

### 9. Look at the cabinet before you call it done

Let `pf render` run to its end: its output piped into `head` stops it
before a picture is written. Then read `layout.png`, `3d-front.png` and
`3d-iso.png`, and each block's schematic, for what authoring-pathfinder
lists under "Checking what you wrote". A clean check does not show a rail
with nowhere to run its wires or a terminal strip on the wrong side of the
plate.

**From:** agents designing control cabinets, 11 Dec 2026.

## Changing this file

Add a rule when a layout made in conversation shows one, with its reason
and the cabinet it came from. Delete a rule once `pf-cabinet` does it by
default or a finding says it in the first pass.
