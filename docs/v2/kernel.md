# The Pathfinder kernel, v2

Pathfinder is a connectivity engine: a source of truth for what connects to
what, in any physical domain, with the path preserved. This page is the whole
contract of its kernel. It is one page on purpose. Anything that does not fit
on it is a library, a derivation, or a consumer, and must not need the kernel
to change. The [paper designs](README.md) are its evidence.

## Three records

**Instance.** A node of the design tree. Every instance owns nets. A *module*
also owns children and declares io. A *component* also owns ports. From
outside, both are a thing with connections.

```jsonc
{"path": "plant/CAB-1/X10", "parent": "plant/CAB-1", "kind": "component",
 "type": "pf.Connector",              // a library record, referenced by name
 "attributes": {"gender": "female"},  // one flat map; see Attributes
 "aspects": {"part": {…}, "mating": {…}}}

{"path": "plant/CAB-1", "parent": "plant", "kind": "module",
 "io": {"x10.loop_p": "plant/net:CAB-1.x10.loop_p", …},   // field → net
 "aspects": {"assembly": {"kind": "cabinet"}}}
```

**Port.** One contact of a component, in one domain, on exactly one net
owned by an ancestor module. "Which net is this pin on" is a field read.

```jsonc
{"id": "plant/CAB-1/X10:face.1", "instance": "plant/CAB-1/X10", "name": "face.1",
 "domain": "electrical", "net": "plant/net:CAB-1.x10.loop_p"}
```

**Net.** An ideal junction of ports, owned by an instance, joining ports
within that instance. A module's net joins ports of its descendants: that is
the authored connection between parts, and the ports name it. A component's
net joins ports of itself, and names them: a wire's two ends, a terminal's
two sides, a connector contact's face and crimp, the four supply points of an
input card, the three branches of a tee. One record type; the owner decides
which way the reference runs.

```jsonc
{"id": "plant/CAB-1/net:back.loop_p", "owner": "plant/CAB-1", "domain": "electrical", "name": "back.loop_p"}
{"id": "plant/CAB-1/X10/net:1", "owner": "plant/CAB-1/X10", "domain": "electrical", "name": "1",
 "ports": ["plant/CAB-1/X10:face.1", "plant/CAB-1/X10:back.1"]}
```

A net has a name and, optionally, a class. Everything a wire knows about
itself (gauge, colour, length) belongs to the wire, which is a component.

The **class** says what the net carries, as one word the kernel stores and
never reads: `dc24v`, `dc0v`, `pe`. It is stated on a net type and
travels with it into whichever module owns the net, as the domain does:
`Dc24 = net("electrical", netclass = "dc24v")` (`class` is a Starlark
keyword, so a sheet says `netclass`), and every net made from `Dc24`, made
for a field typed `Dc24`, or passed into one, carries `dc24v`. A net keeps
the first class stated for it; a second, different one is a warning on the
line that stated it. A net that gets its class nowhere has none: the
potential it ends up in decides.

```jsonc
{"id": "plant/net:supply.p", "owner": "plant", "domain": "electrical", "class": "dc24v", "name": "supply.p"}
```

A component's own net may also carry `when`, the state it joins its ports
in; see Conditions.

**Types.** A design also carries one table of the library records its
instances reference by name, written once per type, not per instance: pin
table, attribute schema, datasheet, and whatever else the type's library
put there. The kernel stores it unread, like an aspect; it exists so that
`design.json` is self-contained for consumers that cannot load Starlark.

```jsonc
"types": {"beckhoff.EL3204": {"pins": {…}, "attributes": {…}, "datasheet": "https://…"}}
```

## Invariants

The kernel checks these on every evaluated and every loaded design. A design
that breaks one does not exist.

1. Instance paths form a tree rooted at a module. A component has no
   children; a module has no ports.
2. A net's ports all lie within its owner: ports of the owner itself, or of
   its descendants. A net never mixes domains.
3. A port names exactly one net, owned by an ancestor module, and is named
   by at most one unconditional net owned by its own component. A relay's
   common contact is on its closed and its open net, each with a condition.
4. A module's io fields name distinct nets owned by the module or by an
   ancestor.

Nothing else is an invariant. Whether a wire fits a contact, whether two
housings mate, whether a cable reaches: those are *checks*, a separate and
optional layer described in [checks.md](checks.md). A check produces a
finding and never stops a build. Every rule that was an evaluation error in
v1 for an engineering reason is a finding in v2.

## Derived, never stored as truth

**Nodes.** Ports joined transitively through nets. One node is one
electrical potential, one connected volume, one signal. Every net without a
condition is followed; the kernel does not know or care which instance owns
it. Tracing follows copper, and copper is what a wire is. A node is what is
always joined: a net with a condition is in no node.

**Boundaries.** For each io field of a module: the ports on that net inside
the module, and the ports on it outside. This replaces v1's declared access.
The inside set may have several members (three pads on a board trace); which
of them is the plug is a judgement a library makes from the mating aspect,
not a declaration.

Both are recomputed on every build and ignored when a saved design is loaded.

## Simulation is a consumer

A model is an aspect on any instance, component or module. It says what to
put in place of everything inside that instance, attached to the instance's
ports (for a module: the ports on its io nets) from the inside. A simulation
experiment chooses, per instance, whether to use the instance's own model or
to descend into its children; an instance with no model and no children is
ideal, and its nets are shorts. A terminal is usually left ideal; a wire's
model is a resistor; a cabinet may carry one coarse model for the whole box
or be simulated part by part. The kernel knows none of this: the experiment
walks the same records the viewer reads, and the node derivation is never
asked for anything different.

## Attributes

An instance's attributes are one flat map of values. A value has a source:

| Source | Meaning | Example |
|---|---|---|
| authored | written in the sheet; acts as a constraint when another source exists | `length = mm(320)` |
| derived | computed by a named tool from the design | a cabinet layout's estimated wire length |
| input | supplied to the evaluation from outside | a company parameter database, an as-built record |

Resolution is authored, else input, else derived. When two sources disagree,
a check reports it. The kernel records the source per attribute as
provenance and does not resolve anything itself. Starlark is hermetic, so
inputs reach the evaluation as a loaded generated file or as values passed to
the CLI, never by a query from inside a sheet. `pf build --input FILE`
takes `{"source": ..., "values": {PATH: {NAME: VALUE}}}`: an input fills
what the source left open and takes precedence over a derived value, an
authored value stays and a disagreement is an `attribute-source` finding,
and the file is kept with the build. A wiring lock is the same idea for
whole derived wires: `pf lock` writes them beside their sheet, and every
later build keeps their names and values as input.

A record a tool made says so the same way: an instance or a net may carry an
`origin`, `{"origin": "derived", "tool": "pf-wiring"}`, and
`clear_derived(tool)` forgets a tool's records with its values.

## Aspects

Everything that is not connectivity is an aspect: typed data under a name,
attached to an instance, stored by the kernel unread.

| Aspect | Owner | Carries |
|---|---|---|
| `part` | BOM | purchased-part identity, datasheet, dimensions |
| `assembly` | assemblies crate | which physical unit a module is built as |
| `conductor` | assemblies crate | the two pins of a component one circuit runs between |
| `mating` | connector library | face ports, gender, family, key, cavities |
| `presentation` | viewer | display kind, symbol, lens |
| `model` | simulation crate | what to put in place of the instance's inside |
| `device` | device crate | channels, their bound ports, transport, encoding |
| `requirements` | check engines | constraints stated with `require()` |
| `wiring` | wiring crate | the policy an assembly's unstated wires are derived by |
| `realized` | wiring crate | what each logical net became: the wires and joints that replaced it, and what each point was on |
| `terminations` | assemblies crate | how conductor ends are finished: parts applied to a set of ends, optionally at a contact, stated in a module that sees all of them |
| `layout` | cabinet crate | the policy an assembly's panel is laid out by: its rail, duct and end bracket, and the spacing between them |
| `library.name` | any library | anything, under a namespaced key |

To the kernel a wire and a two-point terminal are the same thing: two ports
and a net of their own. That the wire's ends are in different places, so
that it is a line in a drawing and a row in a connection table, is the
`conductor` aspect. Its owner refuses one whose two ends are not joined
through the instance, and a module that says it is one: a conductor is a
component. A cable carries several circuits and is not a conductor; it is a
module of them.

How an end is finished is not connectivity either. A twin ferrule and two
ferrules clamped together are the same circuit, so a ferrule, a crimp or a
cavity plug is never an instance: it is a `terminations` entry, parts
applied to conductor ends at a joint, billed to the lowest common assembly
of its ends. An instance is something with connectivity of its own, or
something traced or tested; a line on a bill of materials alone does not
make one (decided 30 Oct, K4).

The kernel checks that an aspect name is known or namespaced, and nothing
about its contents. The crate that owns an aspect defines its Rust type,
parses it, validates it, and fails loudly on what it does not understand.
Assembly kind and domain are typed enums in Rust, defined one layer above the
kernel, serialised as the words the kernel stores. The kernel compares those
words for equality and never enumerates them.

## Conditions

A component's own net may carry `when`: the state it joins its ports in. A
relay's contacts, a valve's seat and a switch are such nets. The kernel
stores the condition, refuses one on a module's net, and reads nothing else
of it; its nodes are what is always joined.

```jsonc
{"id": "plant/K12/net:no", "owner": "plant/K12", "domain": "electrical",
 "ports": ["plant/K12:11", "plant/K12:14"], "when": {"energised": ["A1", "A2"]}}
```

The language is `pf-assemblies`': `{"energised": [pin, pin]}`, a coil of the
component; `{"state": name}`, one of its type's declared `states`;
`{"not": c}`, `{"all": [...]}`, `{"any": [...]}`. A state has a value unless
an assumption overrides it: a coil is de-energised, and a declared state is
the instance's attribute of that name, its as-shipped value. From these it
derives the nodes in any state, the as-shipped one being no assumptions, and
each coil's actuation: the nets energising it closes and opens. Requirements
`connected` and `isolated` may name the state they are checked in.

A blown fuse is a fault, not a state: a fuse's net has no condition, and it
`separates` two potentials.

## The layer rule

```
pf-ir          the three records, invariants, nodes, boundaries, provenance
pf-assemblies  AssemblyKind, Domain, the aspect types every tool shares, mates
pf-std         the Starlark library: ComponentType, ConductorType, Cable, Connector, Harness(), Conductor(), require()
pf-harness     formboard file, routed lengths, cut list
pf-cabinet     rail layout file, estimated lengths, panel drawing
pf-sim         model aspect, experiments, SPICE export
pf-device      device aspect, signal naming, telemetry mapping, HAL export
pf-checks-*    the optional check engines, see checks.md
viewer, bom    consumers of records and derivations
```

A crate depends only on crates above it in this list. The kernel depends on
nothing. A new IR record needs a written reason it cannot be an aspect, and a
new invariant needs a written reason it cannot be a check. Pathfinder is
usable with no check crate present.

## Authoring

Builtins that make records, the whole list: `net`, `interface`, `io`,
`config`, `Module`, `Component`, `aspect`, `load`, `NotConnected`, `check`,
`warn`, `error`. Beside them the evaluator has only what a declaration is
typed with: `Interface`, `array`, `conforms`, and the quantity constructors
`mm`, `mm2`, `awg`, `bar`, `DN`. Everything an author normally calls is std,
and `@pf/prelude.star` gives every sheet the std names it would otherwise
load on its first line: `Net`, `Line`, `Board`, `Cabinet`, `Harness`, `Skid`,
`Presentation`, `require`, `Part`.

| Builtin | Does |
|---|---|
| `net(domain)` | the domain's net type: a type where one is declared, a constructor where one is made. std's `Net` is `net("electrical")`. `net(domain, name)` makes one directly |
| `Component(name, pins, nets, type, attributes, aspects)` | one component. A pin is given a net or a port to join it, a net type or nothing for a net of its own, or `NotConnected()`. `nets` are its own, each a list of its pins. `type` is a name, or a record with a `name` that is written once to `types`. `pin_aliases` lets a pin be reached on the returned value under a second attribute name, for a pin whose name is not an identifier; it is the evaluator's and nothing of it reaches the design |
| `aspect(name, value)` | states an aspect of the module being evaluated. A net, port, component or module in the value is written as its id. `append = True` adds to a list, which is how several requirements are stated |
| `io(type)`, `config(type)` | declare a connection or a parameter of the module |
| `Module(path)` | a module file as a constructor |

Naming follows Zener exactly: a net, interface instance, io or config
assigned to a top-level variable takes that variable's name; an explicit
name wins; an interface instance prefixes its generated child nets with its
own name; a net with no name from either source is an error, and so is a
duplicate name in one module. The name is read from the statement itself,
`x = call(...)` at the top level of the module, so a net made inside a
function or a loop is not named for whatever it is later assigned to and
takes an explicit name. A component or module instantiation takes an
explicit `name`, because its children need their paths at creation time and
inferring from a later assignment would mean deferring evaluation.
`NotConnected()` marks a pin left open on purpose, recorded on the component
under `pf.not_connected`. A pin given nothing gets a fresh single-port net,
as in v1, and the interface check bucket, when present, reports it unless
the type marks the pin optional or the sheet marked it `NotConnected()`.
`check(cond, message)` and `error(message)` stop the evaluation; `warn()`
reports and carries on.

```python
field = io(Field)                               # named "field" by assignment
X10 = Connector("X10", ITF = Field, face = field, back = back, gender = "female")
Component("X1.3", pins = {"a": field.p, "b": card.p}, nets = [["a", "b"]],  # the terminal's own net
    type = "hardware.SpringTerminal", aspects = {"part": {"kind": "spring-terminal"}})
Cabinet()                                       # std: aspect("assembly", {"kind": "cabinet"})
```

What a module declared its io as, by interface name and whether it may be
left unbound, is recorded beside the nets under `pf.io`. That is all of
interface typing that reaches the design; the typing itself is the
evaluator's.

A module's io field is a net. If the parent passes one, the field is that
net; if not, the module creates one and the parent gets a handle. The net it
creates is owned by the parent, named after the child and the field
(`plant/net:CAB-1.x10.loop_p`), because the parent is what joins it to
anything outside the child; the root has no parent and owns its own. Each
field is its own net; a junction that two names could reach is exposed under
one.

## Not in the kernel

Links, roles and `link()`. Access and `expose()`. Mating tables and `mate()`.
Layout, placements, routes and `Layout()`. Symbols, representations, SVG.
Overlays as a record type. Any check engine. Io aliases (two fields on one
net): a module exposes one name per junction, and a foil screen's drain is
internal to its cable. Each of these was in v1 or in an earlier draft of
this page, and the twelve paper designs needed none of them.

## Glossary

| Term | Means | Not |
|---|---|---|
| net | an ideal junction of ports within its owner | an ECAD net, which is a node here |
| node | derived: everything one potential, volume or signal | |
| boundary | derived: where a module's io is reached, inside and outside | an access declaration |
| component | an instance with ports and identity of its own: BOM line, cut-list row, test row | a trace, a rail, a weld |
| aspect | typed data owned by a library, stored unread | a kernel field |
