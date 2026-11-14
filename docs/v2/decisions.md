# Decision log for kernel v2

Everything decided between the review of PR #2 and the opening of PR #3, with
the reasoning, so the work can continue from any machine. Dates are 2026.

## 9 Oct · Review of kernel v1 (PR #2)

**Verdict.** The connectivity core was right and the kernel was not small.
v1 claimed eight primitives and had about 45 Rust record types; `model.rs`
was 856 lines of which the four structural records were 40; the kernel
validated SVG path grammar, formboard route sections and connector cavity
insulation ranges; the `extensions` escape hatch was used by no library;
assembly kind and domain were closed enums although the spec called them
library vocabulary; access was declared where it could be derived;
engineering questions (pinout disagreement) were still evaluation errors;
geometry was authored as truth against the design notes' own rule.

**Kept from v1.** Nets between components and something inside components
that preserves the path; nodes derived; checks as findings with an
insufficient outcome; derived mates; solver results never hand-copied into
source. PR #2 was merged as a stepping stone after fixing a real headless-
Chromium zoom bug it had exposed.

## 9 Oct · Links become bonds

The only structural difference between a v1 link and a net is who owns it,
and ownership is what preserves the path. The one-to-one rule was a wart
(EL3054 needed three chained contacts for one bar), attributes on a link were
misplaced (a core has identity, so it is a component), and roles were
library classification. So: a net owned by a component is a bond, n-ary,
attribute-free. A cable is a module of core components.

## 9 Oct · The wire that is ideal and also a resistor

Not a modelling problem. Node derivation collapses every bond, always, and
tracing follows copper. A simulation exporter substitutes a component's
model aspect for its bonds and never asks the kernel for different nodes.
An earlier idea of a collapse predicate on node derivation was withdrawn as
unnecessary. Rule that fell out: something is a component when it has
identity of its own (BOM line, cut-list row, test row, serial number),
otherwise it is a net; a PCB trace is a net.

## 9 Oct · Layout is separate

One schematic IR for every assembly kind. Layout is a separate file per
assembly kind in its own format, keyed by instance path, owned by its own
crate (`pf-harness`, `pf-cabinet`), as KiCad splits schematic and board.
Overlays stop carrying layout.

## 9 Oct · Three edge cases pass

Cabinet connector against harness connector: a check over mating aspects on
two components that share face nets. Wire fits terminal: a check over
attributes on two components that share a net. A breakout harness inside a
cabinet: nested assemblies; a layout tool stops at a child assembly. None
needed layout data; none needed a new mechanism.

## 9 Oct · Not a repo restart

The evaluator's authoring surface, the std and hardware libraries, and the
viewer survive mostly intact; the 2k lines of graph model and derivation are
replaced. Approach: write the kernel on paper, test it against twelve
designs, then code it as a new crate beside v1 with a conformance test.

## 10 Oct · The paper set

Twelve designs in `paper/`. Nine needed nothing beyond the three records.
Three fixed one rule each: one io name per junction, after an io-alias rule
was drafted and dropped (03); the derived boundary is a set and the
connector among its members is recognised by the mating aspect (09);
attributes have sources (12). Also found: a fuse bonds as shipped; `carries` in a formboard
is derivable; v1's `terminations` is redundant with the contact bond;
conditional continuity fits as one reserved `when` field; the software seam
fits as a domain word plus one `device` aspect.

## 10 Oct · Overlays

Not a record. The half that carried layout has its own files now. The half
that carried values from outside the source is real and is now "attribute
inputs": a value is authored, input, or derived; resolution in that order;
disagreement is a finding; provenance recorded per attribute. Starlark is
hermetic, so inputs arrive as a generated file or CLI values. First
customers: a cabinet layout's estimated lengths, a parameter database, an
as-built record.

## 10 Oct · Typed assembly kinds and domains

Agreed that a typed API beats a frozen one. The enums `AssemblyKind` and
`Domain` live in `pf-assemblies`, one layer above the kernel, because the
kernel must not depend on the harness crate's vocabulary (dependency
direction, not future-proofing). The kernel stores and compares the word;
serde makes the file identical either way.

## 10 Oct · Naming follows Zener

Nets, interface instances, io, config and components take their name from
the top-level variable they are assigned to; explicit name wins; unnamed net
is an error; duplicates in one module are an error; interface instances
prefix generated child nets. Zener does not infer component names; we do.
Also taken: `NotConnected()`, `input()`/`output()`, `check()`, `warn()`,
`error()`. Source: diodeinc/pcb `docs/pages/spec.mdx`, read 10 Oct.

## 10 Oct · Length is a constraint

An authored length is a constraint on a derived one, not the only source.
See attribute inputs above and design 12.

## 10 Oct · No bonds: a component's nets are nets

The word "bond" is dropped. Every instance owns nets; a net joins ports
within its owner; for a module those are its descendants' ports, for a
component its own. One record, one rule, nothing special-cased. Node
derivation follows every net. The earlier draft that named component-owned
nets "bonds" and described nodes as "collapsing bonds" was the same model
with an extra word, and the word was confusing.

## 10 Oct · Models at any level

A `model` aspect may sit on a component or a module. It replaces everything
inside that instance and attaches to the instance's ports (a module's: the
ports on its io nets) from the inside. A simulation experiment decides per
instance whether to use its model or descend; an instance with no model and
no children is ideal, its nets shorts. The kernel and the schematic viewer
never see any of this.

## 10 Oct · Checks are three buckets, later, optional

Interface (like KiCad's ERC), manufacturing (fit, keying, gauges across a
contact; per hardware domain), functional (ratings against carried
quantities; per domain, possibly in Starlark). Separate crates, built after
the kernel, never required to use Pathfinder. A generic port-level `accepts`
engine likely covers most of the manufacturing bucket. Termination type is
not a check input. See [checks.md](checks.md).

## 10 Oct · Last pushback before implementation, all seven taken

1. **Naming follows Zener exactly.** Nets, interface instances, io and
   config infer their name from assignment; components and modules take an
   explicit name, because their children need paths at creation time and
   inferring from a later assignment would defer evaluation.
2. **No io aliases.** One junction, one io name; a foil screen's drain is
   internal to its cable. Invariant 4's alias clause is gone.
3. **An open pin is not an error.** It gets a fresh single-port net as in
   v1; `NotConnected()` marks intent; reporting the rest is the interface
   check bucket's job, later.
4. **No two pipelines in one evaluator.** Conformance runs a v1 binary built
   from the pinned main commit against the new one. The schematic viewer
   moves into this PR so main stays usable at every merge; loom and assembly
   views follow with the layout crates.
5. **`Port.net` is the module-owned net**, required; a component-owned net
   lists its ports. The one asymmetry is visible in the representation.
6. **A `types` table** in the design, keyed by type name, stored unread, so
   `design.json` is self-contained without copying a type onto each instance.
7. **No `--input` yet.** Provenance is in the record from the start; the CLI
   input path is built with the cabinet crate, its first customer.

## 10 Oct · Found while coding the kernel: who owns an io net

The examples in the contract showed a net the child created for an unpassed
io field as owned by the child (`plant/CAB-1/net:io.x10.loop_p`) with the
harness plug's port on it. That breaks invariants 2 and 3 as written: the
plug is not inside the cabinet. The invariants win. A net created for an io
field the parent did not pass is owned by the parent and named after the
child and the field (`plant/net:CAB-1.x10.loop_p`); the root, having no
parent, owns its own. It is also the physically right owner: the junction
between a cabinet's connector and a harness's plug is in the plant, not in
the cabinet. Boundaries are unchanged: the ports on that net inside the
module, and the ports on it outside.

## 10 Oct · Found while coding the evaluator and std

- **Naming is read from the statement, not from `export_as`.** An io's net
  has to be known while the module body is still running, so its name
  cannot wait for an export hook. The evaluator reads every top-level
  `x = call(...)` from the syntax tree, as v1 already did for `io` and
  `config`, and a net, interface instance, io or config made by that call
  takes `x`. One mechanism for all four; the rule is unchanged. `x = io(T)
  if cond else None` is read too, which is how a module declares an io it
  only sometimes has.
- **`net(domain)` is a type and a constructor.** `Net` and `Line` are std,
  and they have to work where a type is declared and where a net is made,
  and still see the assignment they are called from. So the builtin returns
  the domain's net type, and calling that makes a net.
- **A prelude.** `Cabinet()`, `Net` and seven other names stopped being
  builtins. `@pf/prelude.star` gives them to every file, so a sheet loads
  hardware and nothing else. The prelude and what it loads see the builtins
  alone.
- **A type record reaches the table through `Component(type = {...})`.**
  A record with a `name` is written once; a second definition under one
  name has to say the same thing. A type's drawings live in its record. A
  drawing made for one instance (a generic connector's rows) travels in
  that instance's `presentation` aspect.
- **A module instance's type is the file it was made from**, and that
  type's record is the file's docstring. `tag` is an attribute.
- **A single wire is a component; a cable of several conductors is a
  module.** `CableType` returns one or the other. A cable's ends are two io
  of one interface with a field per conductor.
- **Two modelling changes that move nodes, both from the paper set.** A fuse
  terminal joins its two points (design 02), and a tank's nozzles are one
  volume (design 10). The conformance test lists both by type.
- **A loaded file is evaluated once per build.** v1 re-evaluated a library
  at every `load()`; with std layered deeper that tripled build time. A
  file loaded for its definitions makes no hardware, so caching it is safe.
- **`--overlay` is gone** with the overlay record; `pf cutlist` and `pf
  connections` keep working without route data until the harness crate
  reads a formboard file. The layouts the examples authored with
  `Layout()` are kept beside their sheets as `*.formboard.json` and
  `*.layout.json`, unread for now.

## 10 Oct · Found while moving the viewer and writing the gate

- **The viewer reads a build once, at its edge.** `PF.read` projects the
  three records, the types table and the derived section onto the records
  its drawings already used. A component's own net of n points is n − 1
  links from its first point. Nodes, mates, boundaries and findings are
  taken from the derived section and never recomputed in the browser.
- **"Is this a wire or a place" is presentation.** v1 answered it with a
  link's role, which the kernel no longer has. A type says `draw =
  "connection"` for material that runs somewhere (a wire, a core, a screen,
  a tube). A cable module says nothing and is folded into a connection when
  it links exactly two things, by the rule the viewer already had.
- **Path data is checked where it is drawn.** The kernel stores geometry
  unread, so the viewer refuses a symbol or a face whose paths are anything
  but path commands and numbers, and falls back to a labelled box.
- **A module's io net is called by its io field inside the module**,
  `x10.loop_p` in the cabinet and `CAB-1.x10.loop_p` in the plant that owns
  it.
- **Conformance passed with three rules and two exceptions.** Renames: a
  cable's `W1:A.3` is `W1/3:a`; a single wire's `W1:A.1` is `W1:a`; one
  hand-written fixture lists its four. Exceptions, by type: a fuse terminal
  and a tank join nodes v1 kept apart. Where v1 declared access, the
  contact it named is in v2's derived inside set, for every example. Of
  v1's twelve reject fixtures, eight still reject, two build and wait for a
  check, and two (`Layout`) are no longer something a sheet can say.
- **Validation has nothing to show until a check crate exists**, except a
  stated requirement, which is reported insufficient. The viewer's tests of
  that view hand it findings in the shape an engine writes.

## 10 Oct · Review of steps 1 to 6

The six implementation commits were reviewed against the contract and the
plan; the full record is [review-steps-1-6.md](review-steps-1-6.md). The
Rust suite and the conformance gate were rerun and pass. In short:

- **The io-net ownership change stands.** The parent owns a net made for an
  io field it did not pass. The contract's earlier examples were wrong.
- **"Is this a conductor" is undecided.** The entry above calls it
  presentation, and the viewer reads it there, but `pf cutlist` reads a
  `length` attribute and a `part` aspect instead. Two readers, two rules. A
  drawing hint should not decide what is cut. Open as O10, to settle before
  the harness crate.
- **The viewer runs on an adapter.** `PF.read` rebuilds v1's links, roles
  and bundles. Accepted for this PR; removing it is part of step 9.
- **What merging switches off** is listed in one table in
  [plan.md](plan.md), so it is accepted once and not discovered.
- **`pin_aliases` is in the builtin table now.** It was in the code and not
  in the contract.
- **Two small fixes belong in this PR**: `termination` leaves
  `ContactSpec`, and `Design::instance` stops scanning.

## 10 Oct · O10: a conductor is an instance with two ends

Agreed on 10 October, after three drafts. It is implemented as the first
commit of the layout PR, because step 7 is what needs it. Four things were
settled while writing it:

- A component conductor has exactly two pins. A third pin, however it is
  joined, makes it a splice. A module conductor has exactly two io fields.
- `Conductor(a = A, b = B)` takes the two io themselves, not their names,
  so a wrong argument fails on that line. The aspect therefore stores a
  module's ends as the nets of those io, which is how any net in an aspect
  is written; the derived conductor gives each end its io name back.
- The evaluator remembers the line each module aspect was stated on. An
  owner that refuses one after evaluation, when the whole design exists,
  reports it on that line and not just against the file.
- The evaluator already runs `pf-assemblies`' check, so a conductor that
  does not conduct fails the build with the instance's path.
- The derived list is written into a build's `derived` section, beside
  nodes, boundaries and mates.

**Today there are three rules.** The viewer reads
`presentation.draw == "connection"`. `pf connections` lists as a conductor
any component with a `length` and a two-port net of its own. `pf cutlist`
lists anything with a `length` and a `part`. They agree on the examples by
luck.

**Why no structural rule works.** To the kernel a wire and a two-point
terminal are the same: two ports, one net of their own. What differs is not
in the kernel at all. A wire's two ends are in different places; a
terminal's two sides are in one place. A layout routes the first and places
the second, and a drawing shows the first as a line and the second as a box
someone looks for by name.

**A conductor is a kind of instance.** It is a component or a module that
carries one circuit between exactly two ends. Each end is one net, the two
ends are named and distinct, and they are joined through the conductor.
Nothing about the net inside is special or marked: it is an ordinary net,
or for a module an ordinary chain of them. The conductor has attributes of
its own (length, colour, gauge) like any instance, and it is one row of a
connection table:

| From | To | Conductor | Colour | Gauge | Length |
|---|---|---|---|---|---|
| X1:back.3 | E1/3:core | W1/3 | GN | 0.5 mm² | 18 m |

| Conductor | Is | End a, end b |
|---|---|---|
| a hook-up wire, a core, a screen, a drain, a tube | a component | two pins |
| a wire with a ferrule and a label at each end | a module: a wire and two ferrules | two io fields, each one net |

The two ends are different on purpose: each can carry a different ferrule,
land on a different kind of contact, and be labelled differently. An
instance with three ends is not a conductor; a Y cable is conductors and a
splice.

**A cable is not a conductor. It is a bundle of them.** A cable carries
several circuits, so it has no single from and to. It is a module whose
components are conductors that share the same two ends, with a `part`
aspect because it is bought as one item. Its cores are the rows of the
connection table, named through it: `CBL1/red`.

**A cable and a harness differ the way a part and an assembly do.**

| | Cable | Harness |
|---|---|---|
| Is | one purchased part | a unit somebody builds |
| Contains | conductors, and nothing else | cables, loose conductors, connectors, ferrules, splices, sleeves |
| Ends | two | any number, with branches |
| Said with | a `part` aspect | an `assembly` aspect, kind harness |
| Has | a cut length | a formboard and a BOM of its own |

A wire with two ferrules is, strictly, a small thing somebody builds. It is
declared a conductor when its author wants it read as one line and one row;
that is the author's statement, and the two-end, one-circuit rule is what
lets them make it.

**Where the fact lives.** An aspect on the instance, `conductor`, owned by
`pf-assemblies`, naming the two ends:

```jsonc
"aspects": {"conductor": {"a": "a", "b": "b"}}        // a component: two pins
"aspects": {"conductor": {"a": "plant/net:n1", "b": "plant/net:n2"}}   // a module: the nets of two io
```

It is an aspect and not a field of the type record because a module must be
able to say it, and a module has no type record of its own to write to. It
is one more name in the kernel's list of aspects it knows; the kernel still
reads none of it.

**What is checked, and by whom.** `pf-assemblies`, which owns the aspect,
refuses a conductor whose two ends do not exist, are the same, are not one
net each, or are not joined inside it. For a component that is one of its
own nets joining the two pins; for a module it is the two io nets being one
node through the module's own contents. A design that claims a conductor
that does not conduct does not evaluate.

**Authoring.** `ConductorType(name, …)` is `ComponentType` for the common
case: it declares pins `a` and `b`, the net between them, and the aspect, so
an author cannot state them inconsistently. `Conductor(a = A, b = B)` is
what a module calls, beside `Harness()` and `Cabinet()`.

**Bought by length is a different question** and needs no new fact: "has a
`part` aspect and a `length` attribute", which is what `pf cutlist` reads
today. A cable and a sleeve are bought by length and are not conductors. A
core is a conductor and is not bought separately. A hook-up wire is both.

**What changes.**

- `draw = "connection"` comes off wires, cores, screens and tubes, which
  become `ConductorType`s. `presentation.draw` goes back to being an
  author's override of how a drawing shows something, read by the viewer
  and by nothing else.
- `pf-assemblies` gets a `Conductor` type and one function,
  `conductors(design)`, giving each conductor, its two end nets, and what
  each end lands on.
- `pf connections` becomes the table above: one row per conductor, from
  that function, with no length test.
- The viewer draws a conductor as a line. It draws a module made only of
  conductors, a cable, as one line too when it links two things, and as a
  box you can open otherwise. That is the folding rule it has today, on the
  declared fact. Whether a line is painted in a colour is whether the
  conductor has a `colour` attribute.
- `pf-harness` (step 7) reads the same function. A formboard segment
  carries conductors; the cores of one cable are carried together.

**A conductor inside a conductor.** When a conductor module contains a
conductor component (the wire inside a wire-with-ferrules), the table shows
the outer one. If the module contains exactly one conductor, the row reads
that one's attributes through, colour, gauge and length, so the author
states them once; an attribute the module states itself wins. With two or
more inside, nothing is read through and the module states its own.

## 10 Oct · Found while writing the harness crate

Step 7. `pf-harness` is rewritten over the v2 records and no longer uses
`pf-graph`.

- **A formboard belongs to a sheet.** `harness.star` has
  `harness.formboard.json` beside it, and every instance of that sheet is
  read against it. Its `assembly` field is optional; when stated it has to
  match the name the harness gives itself, so a file copied beside the wrong
  sheet says so.
- **The board is input and is kept in the build.** A build's output carries
  `layouts.formboards` beside the records, by sheet, so a saved build
  derives the same routes with no file to find. The evaluator reports which
  file each module type came from; it knows nothing about formboards.
- **Routes are derived.** A conductor's end is at the node that places the
  hardware it lands on. The route is the shortest run of segments between
  its two ends, so a board with a loop still has an answer. A segment's
  `carries` is only an override, and what is named in any segment takes
  exactly the segments that name it. Both example boards lost their lists.
- **A cable is routed as one thing.** A module with a `part` aspect whose
  conductors agree on where its two ends are gets one route and one pair of
  findings. Where its cores part ways it is routed core by core.
- **A free end is where the board places the conductor itself.** A node may
  name a cable or a wire, and its end that lands on nothing inside the
  harness, a flying lead, is there. An end that lands only on another
  conductor, a bond lead on a screen, is where that conductor's end is.
- **Three checks, one finding each per carrier.** `route-membership` says
  where it runs, or that the board does not say. `route-length` compares
  the cut length with the routed length. `route-continuity` appears only
  for an overridden route. A harness with no formboard gets one
  insufficient finding, not one per wire.
- **A board that does not read fails the build**, with the file's name: an
  unknown field, units other than mm, a board made for another harness. A
  node that places an instance this build does not contain is a warning,
  because one board serves every configuration of its sheet (settled with
  step 8, below).
- **`pf check` no longer says "stated requirements were not checked"** for
  an open question, because a harness nobody laid out is one too. It says
  some checks could not conclude.
- **`pf cutlist` and `pf connections` live in `pf-harness`** and give each
  row its route and routed length where there is one.
- The showcase board gained two short segments to the screen bond stud.
  Without them the two bond leads had nowhere to run, which the first build
  reported.

Not done here: a route's bundle diameter, and a formboard for
`branched-harness`, which never had a layout.

## 12 Oct · Found while writing the cabinet crate

Step 8. `pf-cabinet` is a new crate over the v2 records.

- **A layout belongs to a sheet**, like a formboard: `cabinet.star` has
  `cabinet.layout.json`, read for every instance of the sheet. It serves a
  cabinet, a board or a skid; a harness has a formboard instead. The board
  example's file lost its `assembly` field, because one board sheet built
  twice is one layout.
- **A layout is a drawing or a measurement.** Without `units` its positions
  order a drawing and nothing is computed from them, which is what the
  showcase and placement examples' files are. With `"units": "mm"` it may
  have an enclosure, rails and ducts, a part sits on a rail at an offset,
  and distances are lengths. Rails and ducts without units are refused.
- **A part's width is its `part` aspect's `width`**, from the datasheet. The
  WAGO blocks and Beckhoff terminals state theirs. The EL9011 end cap's is
  not stated, so its rail's fill is reported insufficient and not guessed.
- **Two checks.** `rail-fill`: every part on the rail has a width, none
  overlaps the next, and the last ends on the rail. `wire-length`: a wire
  between two placed parts has a length to cover, straight along a rail the
  two share and through the nearest duct otherwise, held against the length
  the sheet states. No allowance is added.
- **A length nobody stated is derived.** The estimate becomes the wire's
  `length`, with provenance `derived` by `pf-cabinet`, so the cut list and
  the connection table read it like any other. An authored length stands;
  it is the constraint. `Instance::derive` in `pf-ir` is how a tool writes
  such a value, and `Design::clear_derived` forgets a tool's values before
  it derives them again, so a saved build is never its own input.
- **Hardware a layout does not mention is listed, not reported.** It is
  real and has no position. That is a notice for the drawing in step 9, as
  it was in v1, and not a finding. A cabinet with no layout file gets no
  finding either.
- **A layout serves every configuration of its sheet.** The placement
  example removes a cabinet by config, and a build that fails because its
  layout still places it is wrong. An instance a layout or a formboard
  names that the build does not contain is a warning with the file's name.
  A misspelt path gives the same warning, so it is never silent.
- `cabinet-io` has a measured layout as in design 12: two rails, a duct,
  the EtherCAT block in bus order and strip X1 in sheet order.

Not built, and why:

- **The trivial autolayout.** It places by bus order and io order, and the
  records keep neither: instances are sorted by path. It needs a decision
  on recording instantiation order, or on what else orders a rail.
- **Values from outside the build** (`input` provenance, a CLI file of
  attribute values). Nothing needs it yet; the derived path is the one the
  cabinet crate needed.
- **Duct fill.** It needs insulation diameters, which only some cores state.

## 12 Oct · Found while bringing the drawings back

Step 9, by the short road: the goal was the application as it was before
the kernel changed, on the new kernel. The drawings are unchanged. The
adapter at the viewer's edge, `PF.read`, now also rebuilds the two records
they were written for, and stays until someone removes it.

- **A layout record per assembly**, from `derived.harnesses` and
  `derived.arrangements`: placed instances, the points a bundle divides at,
  runs with their lengths and what each carries.
- **Where a module is reached is derived, and so is what kind of place that
  is.** v1 had `expose(io, at = ..., kind = ...)`. v2 has the kernel's
  derived boundary: the ports inside on each io net. One access per io,
  with a contact per field. Its kind follows from what the ports belong to:
  contacts of a mating housing are a connector, ends of conductors are
  leads, anything else is an entry. A module reached through one of its
  children is reached the way that child is, which is how a junction box is
  an entry that terminates on its strip's terminals.
- **Two words come from what a module calls itself.** A module whose
  presentation kind says terminal strip is reached at terminals, and one
  that says lead ends at leads. Nothing else in the records says so. This
  is a heuristic in the adapter and the first thing to replace when access
  kinds get a proper home.
- **Every io with something inside is a way in**, landed or not. v1 showed
  only what a sheet chose to expose, so cabinets now show more: the
  showcase cabinet's six field io nobody lands on, a junction box's
  instrument side. A harness's built and unlanded third leg is drawn
  because of the same rule.
- **A cable has no assembly of its own.** It was a component in v1 and
  opened on its connectivity. It is a module now, and still does.
- **Tests.** All fifteen browser tests and three model tests that were
  skipped run again. Changed in them: ids of links, the wording of route
  findings, W6 being routed, the board instances sharing one layout, and
  the completed-placement variant being a copied directory with a
  completed layout file, because a layout is no longer configurable from
  the sheet.

Known rough edge: a harness whose `pe` io is bonded to the cabinet's earth
is drawn with a leg towards whatever else is on that net, the supply in the
showcase. It is true to the nets and reads oddly.

## 12 Oct · The three requirement checks v1 verified

`pf-checks` is a small engine for the requirements that need nothing but
the design: `connected` and `isolated` are read off the derived nodes, and
`max-length` off the subject's `length`, whoever supplied it. They run
after the cabinet crate has written its derived lengths. A build passes the
engine's list to `unverified`, so a requirement is reported once: verified
here, or not verified. `voltage-drop` and anything else stay insufficient.
This is the first piece of the optional check layer in
[checks.md](checks.md) and not the engines it describes.

Still missing from what v1 reported: whether a mated pair fits, and
whether a wire fits its contact.

## 12 Oct · Deleting v1

Step 10. `pf-graph` is removed; nothing depended on it since the harness
crate was rewritten. `docs/kernel.md` and `docs/module-boundaries.md` are
deleted, and `kernel-v1-review.md` and `goals-in-my-words.md` are in
`work/archive/`. `pathfinder/README.md` is rewritten for the surface as it
is: the builtins, std, the layout files, the checks, the records. Its
examples were evaluated before they were written down. A design file the
first kernel wrote is refused with a message to rebuild it from source.

- **The conformance test stays for now.** It builds the first kernel from a
  pinned commit, not from this tree, so deleting the crate does not touch
  it. It ties every example's nodes to what v1 produced, which was the
  point while the kernel was being proven and becomes a brake once examples
  change for their own reasons. Removing it, and its minute of CI, is a
  decision to make when the first such change arrives.
- **An io is what a module shows the outside.** The showcase cabinet
  declared six field circuits as io that nothing outside ever lands on;
  they are the field side of its own terminal strip. v1 hid this, because
  only an `expose()` made an io a place in a drawing. They are plain
  interface instances now. Nodes are unchanged; the cabinet has four ways
  in, its supply and three connectors, where it showed ten.

## 14 Oct · Removing the adapter

The last of step 9. `PF.read` is gone, and with it the pass-through for
designs that already carried `links`. `PF.index` takes the build as `pf
build` writes it. What a drawing needs that no record states, such as what
kind of place a module is reached at or the points of a loom, is derived
from the records and the derived section, in `index` and `loom`.

- **A part's own nets are nets.** v1's pairwise links with a role are gone.
  A component's net of n pins is drawn inside its box from its first pin to
  each of the others, as the links were. Following a potential now lights
  those nets too, because the derived node lists them; the stand's probe
  node is eight nets between parts and fifteen in all.
- **What runs somewhere is `derived.conductors`**, the records `pf
  connections` reads. A conductor is drawn whole between the nets its ends
  sit on, so a wire with ferrules is one run as its module conductor and
  needs no special case. An edge carries the conductors it is made of and a
  count of circuits.
- **io is read flat.** A lead is named as the io records it (`x10.loop_p`,
  `spare[0]`), and the interface name comes from the `pf.io` aspect. The
  `bundle:` records are gone.
- **Aspects are read where they are.** `instance.aspects.part`,
  `.assembly`, `.presentation`; assembly kinds are compared lowercase, as
  the build writes them. A symbol resolves through the instance's type, or
  its own `definition`.
- **Documentation belongs to the type.** Rewriting a type's doc changes no
  instance record, so a comparison also compares what an instance is shown
  with: its drawings and its type's doc.
- **A union of two builds stays honest.** Access is resolved in each build
  and kept whole. Removed hardware whose type was redrawn keeps its old
  symbol, written into the instance as `definition`; the `previous.N`
  aliases are gone.
- **A termination stub takes the colour of the one adjacent conductor that
  records one.** v1 excluded screens by their role. A screen records no
  colour, so a drain beside it still colours the stub.
- **A loom reads the routes the harness crate derived.** A segment's
  conductors are the routes along it. Routed and unrouted name each
  outermost conductor, matching what a segment's `carries` lists.
- **Checked by parity before the tests.** Every scope of nine example builds
  was projected by the old viewer through its adapter and by the new one:
  boxes, edges with labels, counts and colours, symbols, carriers, access,
  looms, views, domains and identity. They are identical.
- **Tests.** 50 model tests, one fewer: the read-model version gate it
  tested is gone. The flying-leads browser test builds a real variant of the
  showcase with lead ends instead of editing an access record, since access
  is no longer stored in the build.

## 14 Oct · Wires by rule, typed nets, terminations at joints

Started from "is a ferrule the wire's or the terminal's?" and ended at how
little a design should have to author. Worked out on paper in
[13](paper/13-wired-by-rule.md) and [14](paper/14-twin-ferrule.md).

**Implicit to author, explicit in the IR.** EPLAN generates wires from
drawn connections and keeps the connection a line property; Capital
synthesises wiring from logic by rule. Pathfinder takes the second idea and
not the first: a derived wire is the same `ConductorType` component an
authored one is, so no consumer needs a second code path. Fewer primitives
is what makes every derivation free for every consumer.

**Derivation is lowering.** L1 (logical nets) → L2 (conductors and joints)
→ L3 (lengths, terminations). Each level is a whole design under the four
invariants; each pass is checked by node equivalence with the level above.
Authored beats derived, for instances as for attributes: a pass only fills
what the sheet left open. `pf lock` pins a pass's output as `input` so a
rule or catalogue change becomes a finding and a diff, never a silent
change.

**Typed nets: decided.** The net record gains an optional `class`, a word
the kernel stores and never reads, stated with `net(domain, class = …)` and
carried by typed interface fields. A field and not an aspect because it
travels with the net's type into whichever module owns the net, like
`domain`. A class belongs to a potential; two in one is a finding. Not yet
in [kernel.md](kernel.md); it goes in with the first pass that reads it.

**Potentials and groups.** Derived in `pf-assemblies` beside mates. A
potential is a node split at component nets whose type `separates` (a
fuse). A group is ports joined without a conductor: interchangeable landing
points.

**Terminations live at the joint: decided 30 Oct, from 14.** A termination is a
set of parts applied to a set of conductor ends, optionally at a contact,
stored in a `terminations` aspect. A twin ferrule decides it: no attribute
on one end or one contact can hold two ends in one part, and the netlist of
a twin ferrule and of double clamping is identical, so it is not
connectivity. It is stated in the module that sees all its ends, selected
from the contact's landing table by a generic engine, and billed to the
lowest common assembly of its ends. `CrimpFerrule` and `LeadEnds` go,
and so does O10's "wire with ferrules is a module" row.

**Library modules shown as components: proposed, not designed.** Folding is
viewer policy, not a kernel kind: modules from an external package fold by
default, a library explorer shows each definition once, and a finding
inside a folded module surfaces on the fold. With terminations off the wire,
wires no longer need it.

## 29 Oct · Back to v1's feature set

Every example's reports were compared with the pinned v1's, check by
check and message by message.

- **Mating and contact fit are verified again**, in `pf-checks` beside the
  requirements, and say what v1 said. Only one input changed: v1's
  `terminations` map, cavity to crimp port, is gone, as design 06 said it
  could be. The wire in a cavity is the outermost conductor with an end on
  a net the contact joins its face port to. Two there is insufficient, as
  v1's "several conductors share the potential" was.
- **Route findings stay as step 7 made them.** v1 reported continuity for
  every routed wire and membership per wire of an unrouted harness; v2
  derives routes, so continuity is only a question for an overridden
  `carries`, and an unrouted harness is said once. Fewer findings, same
  questions answered.
- **A sheet built on its own takes the layout beside it.** It is the root
  and is named after its file, so the layout's assembly name is only held
  against an assembly below the root.
- **`--overlay` stays gone.** Layout files took its layout half; measured
  lengths wait for attribute inputs, which are still not built.

## 30 Oct · Direction after kernel v2

Four calls, made on a decision board that set out the open questions of
designs 13 and 14 and of the contract. Everything smaller was settled with
them and is listed after.

**How options are judged.** This project is exploratory and nothing
depends on it. The size of a change, a migration or a tedious rewrite is
never a reason against an option; how well it serves the end goal is the
argument. Recorded for every session in `CLAUDE.md`.

- **Design 13 is built, in six stages.** Typed nets; potentials and groups
  in `pf-assemblies`; landing tables for the WAGO strip and the Beckhoff
  terminals; `pf-wiring` realize, equal to the design on every existing
  example; `pf lock` and the input path; the terminate pass. The acceptance
  test is cabinet-io's thirteen wires, re-derived.
- **A tool can create records, and the record says so.** Instances and nets
  gain an optional `origin`, the same shape as an attribute's provenance,
  stored and never read by the kernel. `clear_derived(tool)` drops a tool's
  records as well as its values, and `pf lock` turns `derived` into
  `input`. One design file per build. This goes into [kernel.md](kernel.md)
  with the first pass that writes records.
- **One landing table says what a contact takes.** It lives on the type,
  per contact port, in the shape design 14 gives it. The checks verify
  against it and the terminate pass chooses from it. `ContactSpec` in the
  mating aspect and the `accepts` sketch in [checks.md](checks.md) are
  replaced by it.
- **Terminations live at the joint** (above, 14 Oct), and with them the rule
  for what an instance is: something with connectivity of its own, or
  something traced or tested. A BOM line alone is not enough. Ferrules,
  crimps and cavity plugs are parts on a `terminations` entry.

Settled with them:

| | Question | Decision |
|---|---|---|
| K2 | A derived wire's name across rebuilds | Policy numbering, pinned by the lock, keyed on the wire's two end points; parallel wires take an ordinal. |
| K3 | Who reads type data | Each key of a type record has one owning crate and a typed parser, as aspects do. |
| K5 | Trace through a fuse | Tracing and `connected`/`isolated` stay on nodes. Potentials drive class, colour and gauge rules; the viewer marks where a separating part splits one. |
| K6, O4, O9 | Interface typing in the IR | The interface name and each net's class. Nominal typing stays in the evaluator. |
| K7 | `when`, device, model | Decided with their examples: 07, 08, 11. |
| W2 | Wire colour | From the potential's class; an interface field may state a colour that wins, so a 4–20 mA loop stays white. |
| W3 | Which point a wire lands on | The nearest free point by layout distance where the cabinet has a measured layout, sheet order where it has none; the lock pins the result. |
| W4, O13 | One file or one per level | One design, with a `realized` aspect for the logical lens. |
| W5 | Library facts | `separates` and `construction` ports, and a jumper slot of its own on TOPJOB S (back on 2 Nov). |
| W6 | Policy scope | One per project, inherited from the nearest ancestor, overridable per assembly. |
| T2 | Module conductors | Removed; their only user was the wire with ferrules. |
| T3 | Unterminated ends | A finding where an end lands on a contact with a landing table, or sits in an assembly with a wiring policy. |
| T4 | Termination parts on the BOM | The BOM reads `terminations` and bills each part to the lowest common assembly of its ends. |
| T5 | Naming a wire end in a sheet | `to =` a far point for derived wires, `ends =` a port for authored ones; records store port ids. |
| T6 | Where a termination is stated | Any module containing all its ends; an end covered twice is a finding. |
| T7 | A termination's origin | Inside the entry, defined by `pf-assemblies`. |
| T8 | Folding library modules | With the first example that uses one. |
| H1 | Values from outside the build | Built with the lock; `--input` on the same code. |
| H2 | The conformance test | Each example's node sets frozen as goldens; the pinned v1 build leaves CI. |
| H3 | Viewer leftovers | A mate between two bodies is drawn on the Assembly sheet as the two halves meeting; the new empty states stay. Only a pair whose bodies mate with nothing else is joined; a body plugged into several others is counted in the sheet notice until an example shows how to arrange it. |
| H4 | CI runner | Unpinned with the Playwright upgrade that supports Ubuntu 26.04. |

## 31 Oct · Found while writing the landing table

- **One record, every landing.** `Landing` on the type, per pin, replaced
  `ContactSpec` in the mating aspect. `contact-wire` now checks terminal
  points too: cabinet-io's 34 hook-up wire ends pass, and the showcase shows
  two things it always had. JB-1's 24 AWG cores are thinner than a TOPJOB S
  block takes (22 to 12 AWG), and CAB-1's PE block has two wires in a point
  that takes one.
- **Unstated is not unlimited.** A landing with no insulation range has not
  said, and a wire landing on it is insufficient, as the Phoenix family
  intends. A clamp says `UNLIMITED`.
- **Gauge is sizes or ranges.** A crimp contact lists sizes; a clamp and the
  Phoenix catalogue state ranges, AWG ones either way round. Units are never
  converted.
- **The jumper slot waits (W5 changed).** Occupancy counts conductors, and a
  jumper bar is not one, so a bar on p1 no longer makes p1 look taken; that
  was the reason for the slot. A slot pin of its own would put an unused
  socket on every block of every strip. It comes back when an assembly
  instruction or a drawing has to say where a jumper sits.

## 2 Nov · Found while wiring by rule

Stage 4 of design 13 and K1, built: `pf-wiring` realizes cabinet-io's
thirteen wires from a sheet that states none.

- **A record says a tool made it.** `Instance` and `Net` carry an optional
  `origin`, the shape of an attribute's provenance. `clear_derived(tool)`
  drops a tool's records with their ports and nets.
- **Realization rewrites, so it restores.** It replaces a logical net with
  joints, which dropping records cannot undo. The `realized` aspect keeps
  what every point was on, and `pf_wiring::restore` puts the sheet back
  before a saved build is wired again.
- **Sheet order does not survive evaluation.** The evaluator sorts records,
  so W3's fallback is pin order: groups by their first port, points by id.
  Named points come first (authored beats derived), then the nearest by a
  measured layout's distance, then pin order. In cabinet-io a 0 V wire now
  lands on X1.N2 point 1, the nearest rail block, where the hand-wired sheet
  had point 2: the same node.
- **The jumper slot is back (W5 as decided).** Realization is the reader the
  31 Oct entry was waiting for: with the bar on p1, every rail block looked
  like a group of its own and wanted a wire to the bar. TOPJOB S blocks have
  an optional `jumper` construction pin, the bar's legs are construction
  pins, and a separating block has no slot.
- **The PE block has a rail foot.** 2002-1207's bond to its rail is a
  `rail` construction pin, so the PE rail is one group and needs no wire;
  the clamp `p2` the sheets used for it before is free. Both cabinets use it.
- **`netclass`, not `class`.** `class` is a Starlark keyword; sheets say
  `net("electrical", netclass = "dc24v")`, and the record says `class`.
- **`wiring` and `realized` are kernel-known aspect names**, owned by the
  wiring crate. `AspectError::new` is public, so a crate that owns an
  aspect can refuse one.
- **A derived wire's length is the layout's.** `wire-length` holds stated
  lengths only, so it reports a derived wire as not applicable.

## 2 Nov · Found while writing the lock and the input path

Stage 5 of design 13 and H1, built.

- **A lock is a file beside the sheet**, `cabinet.wiring.lock.json`, read
  like a layout and kept with the build. It lists every derived wire by its
  two end points relative to the module, with its name, colour and gauge.
- **A locked wire keeps its points, name and values.** Point selection
  prefers a pair of points a locked wire has, so a built wire does not move
  because another changed; its colour and gauge are inputs from the lock.
- **Every difference is a `wiring-lock` finding, and a fail**: a wire the
  rule derives that the lock lacks, a locked wire the rule no longer
  derives, a value the rule would now set differently. A lock's whole point
  is that a change is reviewed, so none of them is quiet.
- **`--input` on every command.** Values are applied after wiring and
  before any tool derives one, so an as-built length reaches a derived wire
  and beats the layout's estimate. An authored value stays, and a
  disagreement is an `attribute-source` fail. A path the build lacks is a
  warning, as for layouts.

## 3 Nov · Found while terminating at the joint

Stage 6 of design 13 and design 14, built.

- **A termination is an aspect entry, stated three ways.** `land(at, ...)`
  and `terminate(...)` in std `terminations.star`, with `Ferrule`,
  `TwinFerrule`, `Crimp`, `Lug`, `Bare` and `CavityPlug`. Ends are named
  by port (`ends`), by the point at the other end (`to`), or by the nets
  they sit on inside the stating module (`on`), which is how a harness says
  its leads on `jb` are ferruled without reaching into its cable module.
  With only `at`, every end landing there.
- **Parts are records, not types.** A termination's parts are small part
  records inline; `ferrules.star` has generic DIN 46228-4 ferrules and the
  `FERRULES` catalogue. Nothing about a ferrule needs a type table entry.
- **The terminate pass runs under a policy with a catalogue.** The form comes
  from the landing's forms, the wire's `stranding` (new on `Core` and
  `HookupWire`) and the policy's `ends` preference; the part from the
  catalogue by form and size. More ends than a clamp takes singly share a
  twin form when there is one. cabinet-io's 26 ends become 25 ferrules and
  one bare end: the fuse block takes collared ferrules only from 1 mm².
- **T3 as decided:** an end on a contact with a landing table, or wired by
  a policy, that nothing finishes is insufficient, with the reason when the
  pass tried. cabinet-io's field cables land on the strip at plant level,
  where there is no policy, and say so.
- **Checks:** an end in two terminations fails; so does a termination at a
  contact whose landing names no such form; so does one stated in a module
  that cannot see all its ends.
- **The BOM reads them (T4).** `derived.terminations` carries each with its
  ends resolved and its assembly; `pf bom` and the viewer list the parts.
- **`LeadEnds`, `CrimpFerrule` and module conductors are gone (T2).** A
  harness's leads are its cores' own ends; `conductors()` refuses a module
  that says it is a conductor, and `Conductor()` left std.
- **The lock pins terminations too.** `pf lock` writes every derived
  termination at a contact; a rebuild keeps it as input where its ends still
  land there, and a catalogue or rule that would now choose another form or
  part is a `wiring-lock` fail.

## 3 Nov · O2 settled: conditions on a part's own nets

Design 07, built as it was drawn, with one change found while building it.

- **The kernel stores `when` and reads none of it.** Only a component's own
  net may carry one. Nodes follow unconditional nets only, so a node is what
  is always joined, and a conditional net is in no node. Invariant 3 counts
  unconditional nets: a relay's common contact is on two conditional nets.
- **The language is small JSON**, owned by `pf-assemblies`:
  `energised(a, b)`, `state(name)`, `Not`, `All`, `Any`, written with std
  `conditions.star`. It is checked against the part: the coil's pins exist,
  and a state is one the type declares.
- **A state is an attribute.** `ComponentType(..., states = {"open": True})`
  declares it with its as-shipped value; an instance fitted otherwise says
  `open = False`. A coil is de-energised as shipped. This is the change from
  design 07, which had states with no home.
- **Derived above the kernel:** `nodes_under(design, assumptions)`, the as-
  shipped state being none, and `actuations`, each coil with the nets it
  closes and opens, written to `derived.actuations`. `pf netlist --assume
  PATH.STATE=BOOL` gives a state's nodes; `require("connected" | "isolated",
  ..., assume = [Assume(part, state = value)])` is checked in that state and
  says which in its message.
- **Library:** `Relay1CO`; the hand valve's seat is joined when `open`; the
  normally closed solenoid valve's seat when energised. The pressure
  regulator gained a net and `separates`: gas flows through it, the pressure
  does not, so it is one node and two potentials, the fluidic fuse. With it,
  design 10's question has its answer: the showcase's supply reaches the tank
  with FV-201 energised, and stops at HV-001 when that is closed.
- **A fuse stays unconditional:** blown is a fault, not a state.
- **Not built:** an actuation path that chains output, coil and contact into
  "output 1 drives FV-201" on its own; the actuations are what such a chain
  steps through, and the device crate (O3) is its first customer.
- New example: `examples/relay-valve`.

## 14 Nov · Schematic and layout; the panel at scale

- **The two drawings are Schematic and Layout.** Connectivity was a
  question every view answers, and Assembly was the name of the aspect that
  says what physical unit a module is built as. The views, their code
  (`layout.js`, `PFLayout`, `projectSchematic`), the example
  `layout-placements` and the docs say Schematic and Layout. The `assembly`
  aspect keeps its name: a cabinet is an assembly, and it has a layout.
- **A measured layout is the plate as built.** It has a `panel` (the
  mounting plate, origin at its top left, y down) in place of `enclosure`;
  every part is drawn and checked at the size its `part` states, `width`
  along the rail, `height` on the panel, `depth` off it, as the catalogue
  gives them. The Layout view draws it to scale with `panel.js`; a part
  with no stated height is drawn dashed at a nominal one and said.
- **Nothing on a rail has an offset.** A rail lists what it `holds` in
  order, with `{"gap": mm}` where it is left empty; each part starts where
  the one before it ends. Offsets were widths added up by hand, and the
  rail-fill overlap they made possible is gone with them. `placements` are
  for parts off any rail, at their centre.
- **Mounting hardware is part records, named by the layout.** A rail, a
  duct, an end bracket and an end cover have no connectivity, so by the
  rule of 30 Oct they are not instances. A library defines each as a part
  record, as it defines ferrules, and the layout names it as a `load()` path
  and a name, `"@hardware/phoenix.star:CLIPFIX_35"`, resolved by
  `pf_eval::library_values` from the sheet beside the file. The resolved
  records are kept with the build in `layouts.parts`, so a saved build bills
  and draws the same parts. That is a name in a string, unlike a sheet's
  values; the layout is a file a layout tool will write, as a board file
  names footprints, and an unknown name fails the build naming the file and
  what the library does export.
- **They are on the bill.** `pf bom` and the BOM view list each under the
  layout's assembly: rails and ducts by cut length, brackets and covers with
  their rail and offset. A rail or duct with no part is drawn and not
  billed.
- **A part fitted into others is where they are.** A part whose every pin
  is a `construction` pin, a plug-in bridge or a jumper bar, is placed over
  the placed parts on the other side of those joins, with `on` naming them.
  It is never unplaced and never a wire end.
- **`panel-fit` is a third check:** everything on the plate, and nothing
  overlapping a part, a duct, or a rail it is not on.
- **Where a ferrule ends up was already recorded; the bill now says it.**
  A termination names its conductor ends and, at a contact, the contact.
  Each termination line in `pf bom` carries `fitted`: the ends, the
  conductors, the contact and its component; the BOM view offers "Fitted at"
  beside the wire. Nothing is drawn.
- **Library data, read 14 Nov** from the manufacturers' pages: Phoenix PT
  2,5 family, FBS bridges, PT 4-HESI, PLC-RSC- 24DC/21, QUINT4-PS/1AC/24DC/5,
  NS 35/7,5 PERF, CD 40X60 CUS, CLIPFIX 35, D-ST 2,5; WAGO heights; Beckhoff
  12 × 100 × 68 and 44 × 100 × 68 housings, and the EL9011's 5 mm. Three
  things the pages do not state stay unstated and are said in the types: the
  EL9011's height, the relay's terminal markings and the power supply's
  input and output markings.
- New example: `examples/relay-cabinet`. cabinet-io's layout moved to the
  new format and to a spacing that fits; the old one had the 100 mm
  Beckhoff block across its duct. The authored fixture's coupler supply
  wires were 180 mm and the real way is 204 mm; they are 250 mm now.

Not built, and why:

- **Vertical rails**, and rails at any angle: no example has one.
- **Duct fill**: it still needs insulation diameters only some cores state.
- **The enclosure as the plate's source**: no enclosure is sourced; the
  plate's size is the layout's until one is.
- **Wires drawn on the panel**: the estimate routes through ducts, and the
  view does not draw that route yet.

## 14 Nov · How an assembly crate grows: explicit, then a skill, then a solver

Decided while writing [16, layout by constraints](paper/16-layout-by-constraints.md).

- **The first layout solver is explicit.** It builds exactly the layout the
  sheet describes, which rail each part is on and in what order, with gaps
  and spare space, and derives only the millimetres: positions along each
  rail, rail spacing, ducts, brackets and covers. What is not described is
  reported and left unplaced. No coordinate is ever written in a sheet.
- **A described layout always wins.** However clever the solver becomes, a
  layout stated exactly is built exactly, including one it would not have
  chosen.
- **Rules are learned before they are coded.** Cabinets are first laid out
  in conversation through a skill: the author says how parts should go,
  Claude writes the constraints, builds and reports area, wire length and
  findings, and every rule the author gives is recorded in the skill with
  its reason. A rule that holds across cabinets then moves into the solver
  as a default, and the constraint it replaces becomes optional.
- **This is the pattern for every assembly crate**: cabinets now, harness
  formboards, and racks or boards later.
- "Flow" zones (supply, control, field) are dropped: nothing in the records
  can say which zone a part is in. Where cables enter is a fact of the
  enclosure; an order derived from it (hops from the entry over signal
  nets) is a candidate rule for the skill to confirm, not a default.

## 14 Nov · Found while building the explicit layout

The first tier of [16, layout by constraints](paper/16-layout-by-constraints.md).

- **A sheet states its panel as a requirement.** `Panel(Rail(Row(...),
  Gap(...)), ..., plate = ...)` in std `layout.star` is `require("panel")`,
  with the rails, rows, gaps and ends as its parameters and every part as a
  subject. `pf-cabinet` implements it, so it is never reported as
  unchecked; its finding says every part is on a rail, or which are not.
- **The policy is an aspect, `layout`**, stated with `Cabinet(layout =
  LayoutPolicy(...))` and inherited like `wiring`: rail, duct and end bracket
  as part records, and gap, clearance, margin and spare. Its parts are named
  among a layout's parts by keys of its own rather than library paths.
- **A family's end cover is type data:** `ComponentType(..., accessories =
  {"end-cover": part})`, read by `pf-cabinet`. The PT blocks name D-ST 2,5,
  and their part loses `end_cover_width`.
- **A file still wins.** A layout file beside the sheet is what someone
  pinned; with one present the `Panel` is not solved but checked: the same
  parts on the same rails in the same order, or a fail naming the first
  rail that differs.
- **Derived, never chosen:** positions along a rail, each rail as close
  under the duct above it as its tallest part allows, ducts above every rail
  and below the last, the policy's gap between rows that state none, and,
  without a stated plate, a plate as wide as the longest rail with its spare
  share free.
- The relay cabinet's layout file is gone; its sheet states the panel.

## Open

| | Question | Where it is decided |
|---|---|---|
| O3 | The device aspect's exact fields | the device crate, with design 08 |
| O5 | Check engines for the functional bucket: Starlark or crates. The manufacturing bucket reads the landing table (30 Oct) | after the kernel; [checks.md](checks.md) |
| O6 | The model aspect's shape | the simulation crate, with design 11 |
| O7 | Instance count from cable-as-module (stand-1: 59 to about 75) | accepted unless the viewer tree suffers |
| O8 | P&ID practice: line numbering, spec breaks, fittings with identity | ask someone who draws them |
| O11 | Entry contact of an io net with several contacts inside the module | design 15, cabinet entry |
| O12 | Gauge sizing either side of a protective device under one class | with the first stated fuse rating |
| O14 | Layout cost weights: plate area, wire length, duct fill, spare rail, separation | the project's layout policy; [16](paper/16-layout-by-constraints.md) |
| O15 | Standard plate sizes: which enclosure family, sourced | a library entry; [16](paper/16-layout-by-constraints.md) |

## Environment notes

- Work happens in git worktrees under `.claude/worktrees/`; this branch is
  `kernel-v2-paper`, PR #3.
- Rust tests: `cargo test --locked --manifest-path pathfinder/Cargo.toml --workspace`.
  Clippy in CI runs a newer stable than local (1.99 vs 1.98 on 9 Oct), so
  run clippy locally with `-D warnings` and expect CI to be stricter.
- Viewer model tests: `node --test pathfinder/viewer/model.test.mjs`.
  Browser tests need a Chromium. Playwright refuses to install one on this
  OS; use `PF_BROWSER=<path to a Chrome>` (a Nix-profile `google-chrome`
  worked). CI uses Playwright's headless shell, which clamps scroll ranges
  differently from full Chrome; PR #2's last commit added a hidden
  `#zoom-extent` element to make zoom anchoring hold there.
- The viewer's JavaScript is compiled into the `pf` binary, and the browser
  tests run that binary: rebuild `pf-cli` after editing anything under
  `viewer/` or the tests exercise the old page.
- The conformance test compares every example's and fixture's nodes and
  boundaries with goldens in `pathfinder/tests/conformance/`, written from a
  tree that matched kernel v1. Regenerate them with `PF_UPDATE_GOLDEN=1`
  after an intended change and review the diff.
- `gh pr merge` refuses a draft; `gh pr ready N` first.
