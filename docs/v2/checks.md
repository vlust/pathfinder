# Checks: a separate, optional, later layer

Checks answer engineering questions about a design and produce findings:
pass, fail, insufficient, or not applicable. They are not part of the kernel,
they do not hold up kernel development, and Pathfinder is usable with no
check crate present. This page records the shape they will take so the
kernel leaves room for it, and nothing here is scheduled before the kernel
is coded.

## Three buckets

| Bucket | Question | Like | Lives in |
|---|---|---|---|
| Interface | Is the design well-formed as a drawing? Names match across a boundary, io fields all bound, no pin left open without `NotConnected()`, no duplicate net name, one producer per signal | KiCad's ERC | one crate, domain-agnostic, close to the kernel |
| Manufacturing | Can this be built as drawn? Wire gauge and insulation into a terminal or contact; connector family, key and gender; the same gauge on both sides of a contact; pipe DN and PN into a fitting; cable diameter in a gland | a harness shop's incoming review | one crate per hardware domain: electrical construction, fluidic construction |
| Functional | Does it work as intended? Voltage and current ratings of components and conductors against what the circuit carries; pressure class against line pressure; a channel's quantity against the sensor it reaches | an engineer's design review | one crate per domain, or Starlark, see below |

Every bucket has the same three parts: a *subject* found by following shared
nets, *facts* each side states about itself, and an *engine* that compares
them. The kernel's whole contribution is the join: "these two share a net".

## Where the facts come from

| Source | Carried as | Examples |
|---|---|---|
| Datasheets | aspects on library types, written once per product | a WAGO 2002-1201 accepts 0.25 to 4 mm²; a contact accepts 0.5 to 0.75 mm² and 1.3 to 2.1 mm of insulation; a housing's family and key; a valve's PN; a fitting's DN |
| Design choices | attributes on instances | a wire's gauge and length; a pipe's DN and PN |
| Signal classes | attributes on interfaces | `Loop420` carries at most 22 mA; `DigitalOut24V` carries 0.5 A |
| Layout | derived attributes with provenance | routed length; bend radius; duct fill; rail fill |
| Simulation | derived attributes with provenance | node current; voltage at a transmitter |
| Inputs | attributes with provenance `input` | a standard length allowance; a measured length |

Only geometry comes from the layout tools. The manufacturing bucket, which is
what people ask for first, needs datasheet data in the library and nothing
else; that data is the asset that grows with scale.

A termination type (crimp, push-in, screw) is not a check input. It is a
property of the part, useful in assembly instructions if ever, and a linked
datasheet covers it.

## One generic engine for most of the manufacturing bucket

Most "does A fit B" questions have the same shape: a port states what may
land on it, and the conductor landing there states what it is. That port's
statement is its **landing**, one record per pin on the component type
(decided 30 Oct, W1). A terminal block's clamping point and the crimp
contact behind a connector cavity say the same things, so the check that
verifies a wire and the pass that chooses its ferrule read one fact:

```python
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")

point = Landing(
    gauge = [(mm2(0.25), mm2(4)), (awg(22), awg(12))],   # ranges, or sizes as listed
    insulation = UNLIMITED,                               # a clamp; a crimp states a range
    strip = (mm(10), mm(12)),
    forms = [Form("bare", stranding = "solid"),
             Form("ferrule", stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))])])
TopJobS_2002_1201 = ComponentType("wago.TopJobS_2002_1201", pins = {...}, nets = [...],
    landing = {"p1": point, "p2": point})
```

`contact-wire` reads it. For every pin with a landing, it finds the outermost
conductors on that pin's net. Nothing there: not applicable. More than the
landing takes, counting forms such as a twin ferrule: fail. Otherwise each
conductor's `gauge` and `insulation` are held against the landing, never
converted between units: inside, pass; outside, fail; unstated on either
side, insufficient. An insulation range nobody stated is insufficient; a
clamp says `UNLIMITED`. A connector cavity is named by its cavity, found
through the contact's own net from the face, and a cavity with no landing
behind it has no contact anybody specified.

The same shape will serve a ferrule, a splice and a pipe fitting (a `dn`
and `pn` in place of gauge and insulation); only the electrical landing is
built. Mating (family, key, gender, correspondence across a pair) is the
same idea on the pair relation; the pairs themselves are derived in
`pf-assemblies` because the viewer needs them to draw.

## The functional bucket is the flexible one

Ratings against carried quantities need the quantity. Three sources, in the
order they become available: the interface's signal class (coarse, authored
once), a `require()` the author states, a simulation result. The engine takes
the first that exists and says which it used. This bucket is the one most
likely to be written in Starlark against the derived records, or in a crate
per domain, and the decision can wait until there is a kernel to write it
against.

## Cross-domain

Two kinds, neither needing new machinery:

- A component with ports in two domains and a rule per domain (a solenoid's
  coil voltage, its body's PN) is two in-domain checks on one component.
- A path through a component (an RTD channel must reach a resistance sensor;
  an output must reach a load within its switching capacity) is a walk over
  nets, then a comparison over aspects, in the crate that owns the aspect it
  started from.

Manufacturing checks that cross domains (a gland is mechanical, the cable in
it electrical) are rare and are the generic engine with a quantity from
another domain's attributes.

## Geometry checks live with the layout

Cut length against routed length, bend radius at a breakout, duct fill, rail
fill, a harness reaching between two cabinets. These read a layout file and
the design, and belong to the layout crates. Without a layout file they
report insufficient, which is the honest answer.

## Where results go

Every engine returns findings in one shape: check name, subjects, outcome,
message, what it used. The build collects them from every crate present into
the `derived` section of the output. The viewer's Validation view, which
exists, shows them by scope. A `require()` nobody implements is reported
insufficient, never passed.

## Two kinds of file

Connectivity has one source: the `.star` sheets, evaluated into one
`design.json`. Layout has one source per assembly, in that assembly kind's
own format, beside the sheet, checked in: a formboard file for a harness, a
layout file for a cabinet, a `.kicad_pcb` for a board. A layout file
references the design by instance path and can never create a connection.
The build output is still one file: the IR plus a `derived` section that
every crate contributes to, which is what the viewer reads.
