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
commit of the layout PR, because step 7 is what needs it.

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
"aspects": {"conductor": {"a": "A", "b": "B"}}        // a module: two io fields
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
an author cannot state them inconsistently. `Conductor(a = a, b = b)` is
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

## Open

| | Question | Where it is decided |
|---|---|---|
| O2 | Conditional bonds: the `when` expression language | after v2, with the relay example (07) |
| O3 | The device aspect's exact fields | the device crate, with design 08 |
| O4 | Does interface typing survive into the IR beyond a name | step 3 of the plan |
| O5 | Check engines: one generic `accepts` engine for the manufacturing bucket, Starlark or crates for the functional bucket | after the kernel; [checks.md](checks.md) |
| O6 | The model aspect's shape | the simulation crate, with design 11 |
| O7 | Instance count from cable-as-module (stand-1: 59 to about 75) | accepted unless the viewer tree suffers |
| O8 | P&ID practice: line numbering, spec breaks, fittings with identity | ask someone who draws them |
| O9 | Nominal interface typing in the evaluator | kept, lean yes |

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
- The conformance test extracts the pinned v1 commit with `git archive` and
  builds it into `pathfinder/target/conformance` on first run (about a
  minute); later runs reuse it. `PF_V1_BIN` names a v1 binary built elsewhere.
- `gh pr merge` refuses a draft; `gh pr ready N` first.
