# 14 · Twin ferrules, and where a termination lives

**Stresses:** a part that sits on a conductor end but is chosen by what the
end lands on. Two ends in one ferrule, two ferrules in one clamp, a harness
lead sharing a ferrule with a cabinet wire, and a bought harness whose ends
are already crimped. Written 14 October 2026, after design 13.

## The question

A ferrule is crimped onto a wire, so it looks like a property of the wire.
It is chosen by the clamp it goes into: whether that clamp takes a ferrule
at all, how long it must be, whether two conductors may share one. EPLAN
stores the end treatment on the connection end. Zuken E3 and Capital assign
a terminal to the wire end and select it from what the cavity allows.
Today's library makes it a component: `CrimpFerrule`, eight of them in
`LeadEnds`, one net per ferrule.

This design argues for none of the three. **A termination is a fact about a
joint**: a set of parts applied to a set of conductor ends, optionally at a
contact. It is stated or derived at the module that can see all of those
ends, and attributed to whoever builds it.

## Hardware

Three variants, all built on designs 13 and 05.

- **A.** Design 13's cabinet with a three-point +24 V distribution block in
  place of X1.L's four points. Its star has four spokes and three points.
- **B.** Design 05's cabinet, CAB-1, whose prefabricated harness H1 ends in
  eight leads landed on strip X1. A door lamp P1 in parallel with the fill
  valve is wired from X1/3:a, the same point H1's lead 3 lands on.
- **C.** Variant B with H1 bought, its leads already ferruled.

## The argument, in one table

Two 0.5 mm² wires to one clamp, two ways:

| | Nets at the clamp | Parts |
|---|---|---|
| one twin ferrule | `{X1.L:p3, W2:a, W3:a}` | one twin ferrule, two ends |
| two single ferrules, double clamped | `{X1.L:p3, W2:a, W3:a}` | two single ferrules, one end each |

The connectivity is identical; so is the node. The only difference is how the
ends are grouped into parts. So:

1. **A termination is not connectivity.** Made a component, a twin ferrule
   would need three pins and two nets more than the single-ferrule version,
   and swapping one for the other would change the netlist of a circuit
   that did not change. Node derivation and simulation would carry nets
   with nothing to say. `CrimpFerrule` and `LeadEnds` go.
2. **The wire end cannot be the source of truth.** W2 does not know W3
   exists. A twin ferrule as two end attributes is two records pointing at
   each other, kept consistent by a check.
3. **The contact component is not the right home either.** It owns the
   rule (what it accepts) but not the decision: the decision needs every
   conductor end on the net, and the net belongs to the module that made
   the connection, not to the strip's library module.

The inputs meet at the joint, so the fact lives there. The wire's view,
"W2 end a: twin ferrule with W3", is a projection of it.

## Records

A termination is one entry in a `terminations` aspect on a module. The
aspect type belongs to `pf-assemblies`, beside mates, because the BOM, the
harness crate and the wiring passes all read it; the engine that fills it is
`pf-wiring`'s terminate pass.

```jsonc
"aspects": {"terminations": [
  {"at": "plant/CAB-IO/X1.L:p3", "ends": ["plant/CAB-IO/W2:a", "plant/CAB-IO/W3:a"],
   "parts": ["ferrule.twin.2x0_5"], "origin": "derived"},
  {"at": "plant/CAB-IO/X1.L:p1", "ends": ["plant/CAB-IO/W1:a"],
   "parts": ["ferrule.single.0_5"], "origin": "derived"},
  {"at": "plant/CAB-1/H1/X:7", "ends": [], "parts": ["cavity-plug.x"], "origin": "derived"},
  {"at": null, "ends": ["plant/CAB-1/H1/W/3:b"], "parts": ["ferrule.single.0_5"], "origin": "authored"}
]}
```

- `at` is the contact port the parts go into, or null for an end terminated
  before it is landed.
- `ends` are conductor end ports. Empty is allowed: a cavity plug terminates
  a contact, not a conductor.
- `parts` are type names from the catalogue: a ferrule, a crimp contact and
  its seal, a ring lug, a cavity plug. A part used twice is listed twice.
- `origin` is authored, derived, or input (the lock). It sits inside the
  aspect because aspects have no provenance of their own; the aspect's
  owning crate defines it.

The same shape holds everything this design met, and the cases below:

| Joint | Record |
|---|---|
| twin ferrule | one entry, two ends |
| double clamping | two entries at one `at`, one end each |
| three ring lugs on an earth stud | three entries at `EarthStud:PE` |
| crimp contact and seal in a cavity | one entry, one end, two parts |
| empty cavity | one entry, no ends, a plug |
| solid wire pushed straight in | one entry, one end, no parts (`bare`) |
| compression fitting and its olive, tube and its insert | one entry, one tube end, the olive or insert |

**One rule.** Every conductor end in a design is in exactly one termination,
and `bare` counts. An end in none is a finding at the root of the evaluated
design. An end in two is a finding wherever it happens. Every termination
with an `at` must be one the contact's landing table accepts. That is the
wire-fit check of designs 05 and 06, which now reads one record instead of
walking a ferrule component's nets.

The kernel gets nothing. It is an aspect on an instance, stored unread.

## Selection: the contact's table, the catalogue, the policy

The terminate pass runs after realization (design 13) and after layout.
For every landing, meaning a contact port with conductor ends on its net,
whose ends are not already covered by an authored or locked termination:

1. **Inputs.** The contact's landing entry, from the types table; each
   end's conductor attributes (gauge, stranding, insulation diameter); the
   catalogue; the policy.
2. **Forms.** The landing entry lists what the clamp accepts, as forms with
   conditions: one conductor bare if solid, one with a single ferrule, two
   in one twin ferrule. The pass enumerates the ways of grouping this
   landing's ends that the entry allows.
3. **Parts.** The catalogue maps each form and gauge to parts: a single
   0.5 mm² ferrule of the length the clamp needs, a twin 2 × 0.5.
4. **Preference.** The policy orders forms (`ends = "ferrule-if-stranded"`,
   `share = ["separate-points", "twin-ferrule"]`) and catalogue lines (a
   preferred brand). The first allowed answer wins.
5. **No answer** is a finding naming the landing and what it rejected. **Two
   answers the policy does not order** is a finding too; the author settles
   it by stating one.

The decision needs four inputs, and only the joint sees all of them: the
contact's table, every end's conductor, the catalogue, and the policy.
Neither a wire type nor a terminal type could make it alone. The contact
type supplies the table it publishes; it never needs to know a wire library
exists.

The landing entry design 13 gave the TopJobS through block, extended for
this design. The twin-ferrule line is assumed and has to be checked
against WAGO's data sheet before it goes into `wago.star`.

```jsonc
"p1": {"conductors": 1, "gauge": ["0.25 mm2", "4 mm2"], "strip": ["10 mm", "12 mm"],
       "ends": [{"stranding": "solid", "termination": "bare"},
                {"stranding": "fine", "termination": "ferrule", "gauge": ["0.25 mm2", "2.5 mm2"]},
                {"conductors": 2, "termination": "twin-ferrule", "gauge": ["0.5 mm2", "1 mm2"]}]}
```

`conductors` at the top is how many separate conductors the clamp takes. A
form may override it, which is how a twin ferrule puts two conductors into a
one-conductor clamp. Double clamping is allowed only if some form says
`"conductors": 2` with a single ferrule each, and this one does not.

## A · Four spokes, three points

Realization (design 13, step 4) assigns each spoke to the next free point,
and a point's capacity is now the most ends any form the policy allows
puts into it. With `share = ["separate-points", "twin-ferrule"]`, a point
takes a second end only when no group point is free:

| Spoke, sheet order | Point | Why |
|---|---|---|
| X1.F1:p2 | X1.L:p1 | named |
| K1:Us+ | X1.L:p2 | next free |
| K1:Up+ | X1.L:p3 | next free |
| X1.7:p2 | X1.L:p1 | none free; first point with room for a second end |

Terminate then finds two ends at p1, one from the fuse and one to the switch
feed, and the landing entry's twin form takes them: one twin ferrule. It is
valid and it is not what an electrician would do. The natural pair is the
two wires that both go to K1.

**The author says so in L1 terms.** The wires are derived, so the sheet
cannot name them. It names their far ends instead:

```python
X1L = ThreePointBlock("X1.L", p1 = fused, purpose = "+24 V distribution")   # not in wago.star yet
…
land(X1L.p3, TwinFerrule(to = [coupler.us_p, coupler.up_p]))
```

`land(at, *terminations)` is std. It appends authored entries to the
module's `terminations` aspect. `to` addresses a conductor end by the point
at the conductor's other end; that point is stable across re-derivation
when wire names are not. A termination stated before realization is
therefore also a **constraint on realization**: the two spokes to K1:Us+ and
K1:Up+ must land on X1.L:p3 together. The pass honours it before assigning
the rest:

| Point | Ends | Termination |
|---|---|---|
| X1.L:p1 | from X1.F1:p2 | single, derived |
| X1.L:p2 | to X1.7:p2 | single, derived |
| X1.L:p3 | to K1:Us+, to K1:Up+ | twin, authored |

Asking for double clamping instead,
`land(X1L.p3, Ferrule(to = coupler.us_p), Ferrule(to = coupler.up_p))`, is
a finding: the entry above has no two-conductor single-ferrule form. The
netlist is the same in all three versions, as the argument said it would be.

## B · A harness lead and a cabinet wire in one ferrule

CAB-1 from design 05. H1's lead 3 (core `H1/W/3`, end b) and the lamp
wire W-L1 both land on X1/3:a. The net `{X1/3:a, H1/W/3:b, W-L1:a}` is
owned by CAB-1, where the strip and the harness meet.

**Scope.** Only CAB-1's sheet can name both ends, so only there can a
termination joining them be stated. H1's sheet cannot see W-L1, so it cannot
claim a ferrule shared with it. The rule falls out of the tree: a
termination is stated in a module that sees all its ends. It matches the
shop floor. Ends can only share a ferrule if they are crimped together, and
that happens where both are in hand: here, at cabinet assembly, not on H1's
formboard.

```python
land(X1.t[3].a, TwinFerrule())     # no ends listed: all ends at this landing
```

Or nothing at all, and the pass derives the same twin from the strip's table.

**Attribution.** A termination's parts go on the BOM of the lowest common
assembly of the conductors its ends belong to: the assembly that has all of
them in hand.

| Termination | Ends belong to | BOM |
|---|---|---|
| single ferrule, H1 lead 1 at X1/1:a | H1 | H1 |
| twin ferrule, H1 lead 3 and W-L1 at X1/3:a | H1 and CAB-1 | CAB-1 |
| a cavity plug at H1/X:7 | no ends; the contact's assembly | H1 |

The stated location (CAB-1's aspect) and the attribution (H1 for lead 1) are
different on purpose: one is where the decision could be made, the other is
who builds it.

**H1's own documents follow.** The harness crate draws H1's formboard
(design 04) and lists its lead ends from the terminations attributed to H1.
Lead 3 is in none of them, so the formboard says "lead 3: unterminated,
terminated at installation", from the CAB-1 entry that covers it. H1
evaluated on its own has eight free ends in no termination and gets eight
findings. That is right: a harness meant to stand alone has to say how its
ends are finished. Variant C is that harness.

## C · A bought harness, ends already crimped

H1 is bought with ferrules on all eight leads. Its own sheet says so, with
no `at` because it does not know where they will land:

```python
# breakout.star
terminate(*[Ferrule("ferrule.single.0_5", ends = W.cores[f].b) for f in ITF.fields])
```

`terminate(*terminations)` is `land` without a contact. The entries are
authored in H1 and attributed to H1. In CAB-1 they are inputs to the
landing, not choices: the pass checks them against X1's table and builds
around them.

At X1/3:a, H1's lead 3 arrives with a single ferrule and W-L1 needs a
place. The twin form would need the lead's ferrule cut off, so the pass will
not choose it, and the entry has no two-conductor single-ferrule form. The
result is a finding, `X1/3:a: H1/W/3:b is pre-terminated (single ferrule),
the clamp takes one conductor`, with the two real fixes as the options:
land W-L1 on the strip's cabinet side or on a three-point block, or buy H1
with lead 3 unterminated.

## The wire's view

What a wire-processing machine needs is per wire, and it is a projection,
recomputed from the terminations on every build:

| Wire | Gauge | Colour | Length | End a | End b |
|---|---|---|---|---|---|
| W1 | 0.5 | RD | 90 mm | X1.L:p1, single ferrule, strip 10 mm | X1.F1:p2, single ferrule |
| W2 | 0.5 | RD | 180 mm | X1.L:p3, **twin ferrule with W3** | K1:Us+, single ferrule |
| W3 | 0.5 | RD | 180 mm | X1.L:p3, **twin ferrule with W2** | K1:Up+, single ferrule |

The two halves of the twin point at each other here, in the view, where
that is derived and cannot disagree. Lengths are design 13's illustrative
figures.

## The lock

`pf lock` (design 13) records derived terminations with the topology, as
`input`. A locked termination is checked, not re-chosen. A catalogue update
that would pick a different ferrule shows as a finding and a diff on the
next build instead of a new part number on the shop floor.

## What changes

- `CrimpFerrule` and `LeadEnds` leave the hardware library. Design 05's H1
  loses its module E: eight instances, sixteen ports, eight component nets
  and eight module nets. Its leads are the cores' b ends.
- The "wire with a ferrule and a label at each end, a module" row in
  decisions.md's O10 entry goes. A wire with ferrules is a conductor
  component and two terminations.
- `std` gains `land`, `terminate` and termination constructors (`Ferrule`,
  `TwinFerrule`, `Lug`, `Crimp`, `CavityPlug`, `Bare`). Each takes
  `ends = …` or `to = …`, or neither when it means every end at its landing.
- `pf-assemblies` gains the `terminations` aspect type and the attribution
  rule; `pf-wiring` gains the terminate pass; the hardware library gains a
  ferrule catalogue and landing tables.

## Verdict

Nothing in the kernel. A termination is an aspect record keyed by a contact
port and a set of conductor ends; a twin ferrule is the case that proves
the shape, because no attribute on one end or one contact can hold it.
Where it is stated follows from the module tree (the module that sees all
the ends), and so does who builds it (the lowest common assembly of those
ends). That is the same tree that already decides assembly membership.
Selection is the contact's table applied by a generic engine, the
manufacturing bucket's `accepts` engine (O5) used to choose as well as to
check.

## Open

| | Question | Where |
|---|---|---|
| 1 | Does TOPJOB S accept twin ferrules, and in which sizes? The design assumed 2 × 0.5 to 2 × 1. | wago.star, from the data sheet |
| 2 | Wire markers and heat-shrink labels sit on ends too. They are chosen by the wire's identity, not by the contact, so they are probably a projection of designators, not terminations. | with labels on harness (notes.md) |
| 3 | A termination may want identity later, for traceability or a crimp-resistance model. An `id` on the record would do without making it an instance. | pf-sim, when needed |
| 4 | `to = …` names a conductor end by its far point. Two parallel wires between the same two points cannot be told apart that way. Rare in a cabinet, common for doubled supply conductors. | pf-wiring |
| 5 | Jumper combs share a clamp in some families (push-in jumpers in the clamp opening, not a slot). That is a contact and a conductor end in one termination, or a construction port. | with design 13 open 4 |
