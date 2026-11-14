# Kernel v2 on paper

Twelve hardware designs written against a kernel that does not exist yet, to
find out whether three record types are enough before any of it is coded.
Each design says what it stresses, sketches the authoring, lists the records
the evaluator would emit, lists the answers a consumer would derive from them,
and ends with a verdict: what the kernel had to provide, and anything it could
not. The notation below is provisional; the designs are the test of it.

Decided before this set (9 October 2026): the kernel is Instance, Port and
Net; every instance owns nets, and a net joins ports within its owner, so a
component's internal connections are ordinary nets; nodes follow every net;
simulation substitutes a model aspect for an instance's inside; layout is a
separate artifact per assembly kind; `link`, `expose`, `mate` and `Layout`
go. (The paper designs below were written while component-owned nets were
still called "nets"; the word has since been dropped and the designs
reworded. Where "a component's net" appears, that is all it ever meant.)

Decided after reading the set (10 October 2026):

- **Naming follows Zener exactly.** A net, interface instance, io or config
  takes its name from the top-level variable it is assigned to; an explicit
  name wins; an unnamed net is an error. Components and modules take an
  explicit name, as in Zener, because their children need paths at creation
  time. `NotConnected()` marks a pin left open on purpose; an unmarked open
  pin gets a fresh net as in v1 and is a finding of the interface check
  bucket, not an error. `check()`, `warn()` and `error()` are the in-source
  assertions.
- **An authored attribute is a constraint, not the only source.** A value is
  authored, input (a parameter database, an as-built record) or derived (a
  layout tool's estimate). Resolution is authored, else input, else derived;
  disagreement is a finding; the source is recorded as provenance. Inputs
  reach a hermetic evaluation as a generated file or CLI values. This is
  v1's overlay without the layout half, under a different name.
- **Assembly kind and domain are typed enums**, owned by the crate one layer
  above the kernel, serialised as words the kernel stores and compares for
  equality but never enumerates. The author calls `Cabinet()` and `Net()`;
  a Rust consumer gets `AssemblyKind::Cabinet`; the kernel crate knows
  neither.

The contract these produce is [kernel.md](kernel.md); how validation is
organised is [checks.md](checks.md); the reasoning behind every decision and
the open list are in [decisions.md](decisions.md); the order of work is
[plan.md](plan.md).

## The three records

```jsonc
// Instance. Every instance owns nets. A module also owns children and io;
// a component also owns ports.
{"path": "plant/CAB-1/X10", "parent": "plant/CAB-1", "kind": "component",
 "type": "pf.Connector",                       // library record, by name
 "attributes": {"gender": "female"},           // one flat map
 "aspects": {"part": {…}, "mating": {…}}}      // opaque to the kernel

{"path": "plant/CAB-1", "parent": "plant", "kind": "module",
 "io": {"x10.loop_p": "plant/net:CAB-1.x10.loop_p", …},   // field → net
 "aspects": {"assembly": {"kind": "cabinet"}, "interfaces": {"x10": "Field"}}}

// Port. One per contact of a component, in one domain, naming the one
// module-owned net it sits on.
{"id": "plant/CAB-1/X10:face.1", "instance": "plant/CAB-1/X10", "name": "face.1",
 "domain": "electrical", "net": "plant/net:CAB-1.x10.loop_p"}

// Net. Joins ports within its owner. One record whoever owns it; a
// component-owned net names its ports, a module-owned net is named by them.
{"id": "plant/CAB-1/net:back.loop_p", "owner": "plant/CAB-1", "domain": "electrical", "name": "back.loop_p"}
{"id": "plant/CAB-1/X10/net:1", "owner": "plant/CAB-1/X10", "domain": "electrical",
 "name": "1", "ports": ["plant/CAB-1/X10:face.1", "plant/CAB-1/X10:back.1"]}

// Types. One table per design, keyed by type name, stored unread.
"types": {"pf.Connector": {"pins": {…}, "attributes": {…}}}
```

Invariants, all of them:

1. Paths form a tree rooted at a module. A component has no children; a
   module has no ports.
2. A net's ports all lie within its owner, and a net never mixes domains.
3. A port names exactly one net owned by an ancestor module and is named by
   at most one net owned by its own component.
4. A module's io fields name distinct nets owned by the module or by an
   ancestor.

Derived by the kernel, never stored as truth:

- **Node**: ports joined transitively through nets, all of them.
- **Boundary**: for each io field of a module, the ports on that net inside
  the module and the ports on it outside. This replaces v1 access, with no
  declaration.

Everything else (part, presentation, mating, model, device, requirements,
assembly) is an aspect: stored by name, read by the crate that owns it.

## Authoring sketch

Kernel builtins, the whole list: `net`, `interface`, `io`, `config`, `Module`,
`Component`, `aspect`, `load`, plus `NotConnected`, `check`, `warn` and
`error`. Names come from assignment, as in Zener. Everything an author
normally touches is std:

```python
# std: a component type is a function that calls Component once.
SpringTerminal = ComponentType("hardware.SpringTerminal",
    pins = {"a": Net, "b": Net}, nets = [["a", "b"]],          # the terminal's own net
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    part = {"kind": "spring-terminal"})

EL3054 = ComponentType("beckhoff.EL3054",
    pins = {"in1": Pin("1", Net), "supply1": Pin("2", Net), …, "pc_24v": Pin("+24 V", Net), …},
    nets = [["+24 V", "2", "4", "6", "8"]])           # one net, five points

# what Component receives for one instance
Component("X1.3", pins = {"a": field.p, "b": card.p}, nets = [["a", "b"]],
    type = "hardware.SpringTerminal", attributes = {"gauge": mm2(0.5)},
    aspects = {"part": {"kind": "spring-terminal"}})

# a module declares its interface, nothing about how it is reached
x10 = io("x10", Field)
Cabinet(name = "CAB-1")           # std: aspect("assembly", {"kind": "cabinet"})
```

A module's io field is a net. If the parent passes a net, the field is that
net. If not, the module creates one and the parent gets a handle (`cab.x10`).
This is Zener's rule and v1's, minus the bundle record.

A cable is a module of core components. That reverses v1's CR5, for a reason
CR5 did not have: a core has a colour, a gauge, a cut length and a row in a
continuity test, so it is a component, and the thing that owns eight of them
is a module.

## The designs

| # | Design | Stresses | Verdict |
|---|---|---|---|
| [01](paper/01-stand-1.md) | Stand-1 as it exists | Baseline; v1 to v2 mapping | Nothing new. 59 instances become 75. |
| [02](paper/02-cabinet-io.md) | Beckhoff block and WAGO strip | n-ary nets, power contacts, PE by rail, fuse | Nothing new. Chained contacts become one net each. |
| [03](paper/03-shielded-link.md) | Belden 9842 shielded pairs | Cable as module, screen and drain, one junction with two tempting names | Nothing new. One junction gets one io name; the drain is internal to the cable. |
| [04](paper/04-branched-harness.md) | Trunk, breakout, splice, formboard | Layout as a separate file | Nothing new. `carries` is derivable from the formboard tree. |
| [05](paper/05-harness-in-cabinet.md) | Breakout harness inside a cabinet | Nested assemblies, two layout tools | Nothing new. A layout tool stops at child assemblies. |
| [06](paper/06-mated-pair.md) | Two housings, one wrong key, wires that do not fit | Derived mates, checks over aspects | Nothing new. v1's `terminations` map is derivable from the contact net. |
| [07](paper/07-relay-valve.md) | Output card, relay, valve | Conditional nets | The slot is one optional field on a net. Not in v2, but it fits. |
| [08](paper/08-device-controller.md) | EL3204 as a device, bang-bang controller | Software domain, channels, telemetry mapping | Nothing new in the kernel. Domain "software", one `device` aspect, one derivation crate. |
| [09](paper/09-board-connector.md) | Small board with a header into a harness | Traces as nets, boundary with several ports | Boundary is a set; which member is the plug is a library judgement from the mating aspect. |
| [10](paper/10-gn2-skid.md) | GN2 skid P&ID with a line list | Fluidic nets, tees, tank volume, isolation | Nothing new. Isolation analysis falls out of nodes plus conditional nets. |
| [11](paper/11-spice-loop.md) | SPICE export of the 4-20 mA loop | Model aspect substituting for an instance's inside | Nothing new in the kernel. Four exporter rules, one aspect shape. |
| [12](paper/12-cabinet-layout.md) | Two DIN rails, placements, a duct | Cabinet layout file, derived wire lengths, back-annotation | Nothing new in the kernel. The back-annotation question becomes concrete here. |
| [13](paper/13-wired-by-rule.md) | Cabinet IO, wired by rule | Typed nets, a wiring policy, conductors derived from logical nets, node equivalence | One optional `class` on the net record. The thirteen wires re-derive; one colour disagrees with the sheet. |
| [14](paper/14-twin-ferrule.md) | Twin ferrules, and where a termination lives | Two ends in one part, double clamping, a harness lead sharing a ferrule, pre-crimped leads | Nothing in the kernel. A termination is an aspect record at the joint; `CrimpFerrule` and `LeadEnds` go. |
| [16](paper/16-layout-by-constraints.md) | Layout by constraints | A layout nobody draws: constraints as requirements, a layout policy, solver tiers from basic to optimising, the layout file as pins and a lock | Nothing in the kernel. A greedy prototype beats the hand layout; the length estimate must go through the duct before anything minimises it. |

## What the set found

Rules that were not in the decided list and came out of writing the designs:

- **Component or net.** Something is a component when it has identity of its
  own: a BOM line, a cut-list row, a test row, a serial number. Otherwise it is
  a net. A harness wire is a component; a PCB trace is a net; the PE path
  through a DIN rail is a net. (01, 09, 02)
- **One junction, one io name.** A foil screen's braid end and drain end are
  one potential; the cable exposes it once and keeps the drain internal. An
  earlier draft added an io-alias rule for this; it was dropped as a kernel
  rule for one cable type. (03)
- **Default state.** A component's net is the as-shipped, de-energised
  state. A fuse joins its two points; a normally-open contact does not; a
  normally-closed one does, with a condition. (02, 07)
- **Boundary, not access.** The ports inside a module on an io net are a set.
  A connector among them is recognised by its mating aspect, not by a
  declaration. (09)
- **Derivable, so not authored.** Which wire sits in which cavity (06); which
  segments a wire is carried in (04); which valves isolate a volume (10).
- **Attributes have sources.** A cabinet layout estimates wire lengths that
  the cut list wants, a parameter database supplies values a sheet should not
  hard-code, an as-built record overrides both. One mechanism, three
  customers; decided above as attribute inputs with provenance. (12)

## Next

The one-page contract is written: [kernel.md](kernel.md). Code it as a new
crate beside v1 with one conformance test: every example produces the same
node sets under the new `pf` as under a v1 `pf` built from the pinned main
commit. The order of work is [plan.md](plan.md).
