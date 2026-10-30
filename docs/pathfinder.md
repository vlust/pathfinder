# Pathfinder

Design notes for the connectivity engine: what the nouns are, how they
relate, what a Pathfinder project compiles *to*, and which questions remain
open. This document includes future capabilities; the [implementation
reference](../pathfinder/README.md) describes what works today.

Starting point: Diode's Zener language.
<https://github.com/diodeinc/pcb/blob/main/docs/pages/spec.mdx>

The runnable [stand-1 example](../examples/stand-1/README.md) exercises the
implemented subset on a small plant. Software bindings, behaviours, and
overlays below remain design proposals. This is a lasting conceptual reference,
not a committed delivery roadmap. The [decision inventory](../work/README.md)
separates those research directions from unfinished implementation.

## 0. What we take from Zener, and what we add

Zener already gets a lot right, and the parts worth keeping are exactly the
parts that generalise beyond PCBs:

- **A file is a module.** Its `io(...)` declarations are its interface, its
  `config(...)` declarations are its parameters. Instantiating a module is
  calling it. This is the whole abstraction mechanism, and it is enough.
- **Interfaces are bundles of nets** (and of other interfaces), so `Rtd2Wire`,
  `Power`, `Can`, `EtherCat` are ordinary values, not a special language
  feature.
- **Components are leaves**, with pins and attached properties.
- **Nets are explicit values**, created and passed, not implied by geometry.
- **Starlark**: hermetic, no I/O, deterministic, trivially embeddable. The
  design evaluates to data.

What ETEE adds on top, in rough order of how load-bearing they are:

1. **Domains.** A net belongs to one physical domain - electrical, fluidic,
   later mechanical/thermal. One component participates in several.
2. **Topology preservation.** A netlist is not enough (§3). Pathfinder must
   keep the *path*, not just the equivalence class.
3. **Channels.** A module may declare software-addressable channels, which
   makes it a *device*. This is the software seam.
4. **Composition across the seam.** A module can contain hardware *and*
   software and re-export channels (§6).
5. **Tags.** Plant identity for a component, from the process side.
6. **The telemetry mapping** as a first-class export artifact (§8).
7. **Assemblies.** Zener's `Board()` generalised: a module may declare the
   physical unit it is built as, which is what separates a PCB from a
   cabinet from a harness inside one electrical domain (§3).

Everything else here is a consequence of those seven.

## 1. The nouns

| Noun | Definition |
|---|---|
| **Domain** | A physical medium in which connections mean something: `electrical`, `fluidic`, ... Nets never cross domains. |
| **Component** | A leaf instance with ports. Participates in one or more domains. |
| **Port** | A named connection point on a component, in one domain. `inst.port` evaluates to the net at that port (§4), so a port can be passed wherever a net can. |
| **Interface** | A named bundle of nets/ports with a type. `Rtd2Wire`, `DN25`, `Can`. |
| **Net** | The *authored* connection, Zener semantics unchanged: a value created with `Net()` and passed to ports. Zero-length; every port given the same net is directly joined. A net lives in one domain. |
| **Node** | The *derived* equivalence class: nets joined transitively through links. Electrically: one electrical node. Fluidically: one connected volume. Nodes are what the continuous "die pad to sensor" export is made of. |
| **Link** | A *physical realisation* of connectivity inside one component, between two of its own ports (formerly *segment*). This table is the first kernel's vocabulary; the kernel as built has no link record, and a component's own net takes its place ([the kernel](v2/kernel.md)): a wire core, a hose, a pipe run. Its declared, unconditional continuity joins the nets its two ports sit on into one node. Has attributes and identity. |
| **Module** | A parameterised subgraph. A `.star` file. May be pure topology, or may declare channels. |
| **Assembly** | A declaration on a module that it is built as one physical unit by one process: `Board()`, `Cabinet()`, `Harness()`, `Skid()`. Decides the drawing convention, the layout file, the BOM roll-up and the test unit. A module without one is a sheet. |
| **Device** | A module that declares channels and therefore has an address on a bus and firmware behind it. |
| **Channel** | An addressable read/write endpoint of a device, bound to a port or interface of that device. Under the software-domain view (§2) it is simply the device's port in that domain. |
| **Tag** | The process identity of a component: `TT-101`, `PV-204`. Stable, location independent. |
| **Signal** | A named, typed value in the observability layer, produced by a channel that resolves to a tagged component. Under the software-domain view it is the software domain's net. |

`Register` from the earlier drafts is gone as a separate noun - it is just the
transport-level encoding of a channel, and lives inside the channel's binding.

## 2. Domains

A domain is a namespace for nets plus a set of attribute schemas.

- **electrical** - nodes are electrical nodes. Attributes on links: gauge, length,
  colour, insulation, shield, bundle, current rating.
- **fluidic** - nodes are connected volumes at (approximately) common pressure.
  Attributes on links: DN/schedule, medium, design pressure, material,
  insulation, slope.

Two rules make this work:

**Nets never cross domains.** There is no connection between an electrical net
and a fluid net. The *only* thing that spans domains is a component: a solenoid
valve has a `coil: Power` in the electrical domain and `a, b: Process` in the
fluidic domain, and internally a declared behaviour relating them.

**Internal continuity is domain- and component-specific.** A wire connects its
two ends unconditionally, so the nets at its ends are one node. A valve does
*not* connect its process ports (that is the point of a valve), so its ports
are separate nodes even when open. Continuity is a property the component
declares, not something the engine assumes.

This is why the fluidic export is genuinely a separate netlist rather than a
subgraph of one big graph: there is no edge between them to cut.

A domain also owns its **validity rules**, not only its attribute schemas.
Electrical: a net has any number of ports. Fluidic: ports on one node must
agree on medium and pressure class. Software (below): a net has exactly one
producer.

**Software is a domain (proposal).** Everything in §5-§8 gets simpler if the
software seam is not a special mechanism but a third domain with the same two
rules:

- a **channel** is a device's port in the software domain;
- a **signal** is a net in the software domain;
- a **device** is a component that participates in the electrical *and* the
  software domain, exactly as a solenoid valve participates in the electrical
  and the fluidic one;
- `bound_to` is the device's declared cross-domain behaviour (channel `ch0` is
  about whatever is reached from `inputs[0]`), the same kind of fact as
  `coil energised ⇒ valve open`;
- a control module is a component in the software domain only; `consumes` is
  just a signal net passed to one of its input ports;
- the telemetry mapping is the trace through the electrical domain, across a
  device, into the software domain.

Nothing in the authoring surface has to change for this; `io("pv",
Signal(pressure))` is already an ordinary `io()` whose net type happens to be
in the software domain. What it buys is one rule instead of three, and it
tells us where simulation attaches later: a software-domain component's model
is its program.

## 3. Everything is a component; nothing is a document

A PCB schematic, an electrical cabinet drawing, a wiring harness, and a P&ID
are four rendering conventions over the same construct. None of them is a
distinct kind of object in Pathfinder.

- A **PCB** is a module whose leaves are parts with footprints and which
  declares `Board()`.
- A **cabinet** is a module whose leaves are DIN-rail devices, terminal blocks,
  fuses, and internal wiring, and which declares `Cabinet()`. Exactly a
  schematic - engineers already draw these in E-CAD, and the reason KiCad
  gets abused for it is that it is the right data model with the wrong
  library.
- A **harness** is a module whose leaves are connectors, cables, splices and
  backshells, whose `io` is the set of connector faces it presents, and which
  declares `Harness()`.
- A **P&ID** is a module in the fluidic domain whose leaves are equipment and
  whose nets are process lines. Engineers abuse KiCad for this too, and they
  are not wrong to: symbols on a sheet joined by lines is exactly a netlist.
  A P&ID that is built as one unit declares `Skid()`; it is the fluidic
  domain's PCB.

Note what does *not* distinguish them. The domain cannot: PCB, cabinet and
harness are all electrical and share one netlist. The leaves cannot either:
a cabinet contains a PCB with footprints, and a harness's connectors have
footprints on a board. What distinguishes them is a third axis, declared,
not inferred. **Domain** comes from the net type and decides which netlist.
**Module** is the scope and the `io` boundary. **Assembly** is declared on a
module and decides drawing convention, layout file, BOM roll-up and test
unit. Zener already has this for one case: `Board()`. Devices are orthogonal
to all three - a custom valve driver board can be an assembly and a
device, the Beckhoff terminal is a device and a bought leaf.

The consequence is that the electrical export is *one* node-level netlist that
runs continuously from a die pad on a PCB, through a board connector, a harness, a
cabinet terminal block, an I/O card terminal, and out to a sensor. The
assembly boundaries are module boundaries with a declaration on them. They
are where you cut for *drawings*, not where you cut for *truth*.

### Assemblies and views

Hierarchy has two kinds of boundary, and only one of them changes what the
viewer shows.

- **A module with an assembly is a hard boundary.** From outside it is a box
  with its `io`; for a harness or a cabinet that is its connector faces.
  Stepping inside changes the convention: a PCB schematic, a panel wiring
  diagram, a formboard, a P&ID sheet.
- **A module without an assembly is a sheet.** A soft boundary in the
  convention of the enclosing assembly. Whether a viewer draws it inline or
  as a sub-block is a rendering choice, not a data property. A harness
  viewer flattens by default, a PCB viewer shows sheets, same data.
- **What is on screen at once** is everything inside the nearest enclosing
  assembly, with child assemblies collapsed to their faces.
- **The system view** is any module above the assemblies. Its boxes are
  assemblies and its edges are mated faces, not nets. Two harnesses plugged
  together are two boxes joined at a face pair.
- **A component that is nothing but links renders as an edge.** A cable, a
  tube, a wire. Everything else renders as a box. This is why the P&ID shows
  lines between equipment and the harness drawing shows cables between
  connectors from the same graph, with no special edge type.

**Assembly membership follows the instantiation tree.** A relay mounted in the
cabinet is instantiated in the cabinet module; a composite module that needs
its contact gets it through `io` (§6). The alternative, a `placed_in`
attribute on parts instantiated elsewhere, would let one module scatter
hardware across assemblies and turn every BOM and drawing into a query over
placement instead of a walk of the tree. Refused.

Each assembly has a layout view as well as a schematic view, and the layout
is not Pathfinder's: a PCB layout, a panel layout, a formboard, an
isometric. Pathfinder references it by instance path, the way `Board()`
points at a layout directory, and what comes back from it is described in
§9.

### Why a netlist alone is not enough

This is the sharpest constraint on the design, and it is worth stating
plainly. A netlist collapses topology. If `TT-101.rtd_p`, `X1.3`, `W101.4`,
`A3.i0_p` are one node, the netlist says only that - a set of ports. But every
interesting Pathfinder feature needs the *ordered path*:

- "highlight every connector and pin between this signal and this sensor"
- "which cable do I unplug to isolate this branch"
- "generate a continuity test for harness W101 in isolation"
- "compute voltage drop over this run"

So the graph Pathfinder keeps is: **ports joined by authored nets, nets joined
by links, grouped into nodes.** The node is a derived view. The
port/net/link graph is the source of truth. Export a netlist (per node, or
per authored net when a schematic tool wants module-local nets) when a
downstream tool asks for one; never work from it.

## 4. Cables are interfaces (with a caveat that matters)

The intuition is right: at the authoring site a cable should be used the way
an interface is used, and it should carry `gauge`, `length`, `shield`,
`jacket`, `bundle` as attributes.

```python
Rtd2Wire = interface(p = Net, n = Net)

probe = Pt100Probe(name = "TT-101", tag = "TT-101")
jb    = JunctionBox(name = "JB-02")

# A cable is a *generic module* over the interface it carries.
Cable(
    name    = "W101",
    ITF     = Rtd2Wire,
    A       = probe.rtd,
    B       = jb.X1_rtd,
    gauge   = awg(20),
    length  = mm(2400),
    shield  = "braid",
    jacket  = "PUR",
)
```

Used like an interface. But it must *evaluate* to a component with two faces
and per-conductor links between them, because:

- attributes are per-link, not per-net (a run through a terminal block is
  one net and three different wires, with three different lengths);
- splices, shields, and drain wires are real objects with real failure modes;
- a harness must be manufacturable and testable *in isolation*, i.e. as a
  thing with its own boundary and its own connector faces;
- and, per §3, the path has to survive.

So: **an interface describes what a cable carries; the cable itself is a
component.** The two are not in tension - the ergonomics are the interface's,
the identity is the component's. If a cable were only a net bundle, then the
probe pin and the I/O card terminal would be literally the same net and there
would be nothing left to trace.

Connector faces get the same treatment: a connector is a component, and a
mating pair is a connection between two faces whose interfaces must be
compatible (and whose genders must be opposite). In Zener terms the face is
an interface (a bundle of contact nets) that the parent passes to *both*
connector components; the mating check is then "exactly one male and one
female connector on this bundle."

### Port handles are nets

The `A = probe.rtd` above is not Zener: a Zener component only *takes* nets
and exposes nothing. The reconciliation is one rule, and it is what makes
harness authoring tolerable:

> A port that is not given a net at instantiation gets a fresh one, and
> `inst.port` (or `inst.interface`) evaluates to that net (or bundle).

So `probe.rtd` *is* an `Rtd2Wire` bundle, and passing it to the cable's `A`
is ordinary net-passing. Both styles coexist: `Tube(a = gn2.out, b = hv.a)`
for the P&ID engineer who thinks in equipment, `Net()` first for the PCB
engineer who thinks in nets. The graph is identical either way.

## 5. Modules, devices, channels

A module becomes a **device** when it declares channels:

```python
# BeckhoffEL3202.star  - 2-channel RTD input terminal
inputs = io("inputs", array(Rtd2Wire, 2))
ec     = io("ec", EtherCatBus)

device(
    kind      = "EL3202",
    transport = ethercat(),
    channels  = [
        channel(
            name      = "ch%d" % i,
            bound_to  = inputs[i],
            direction = "in",
            quantity  = temperature,
            unit      = celsius,
            encoding  = fixed_point(storage = "i16", scale = 0.1),
            binding   = coe(index = 0x6000 + 0x10 * i, subindex = 0x11),
            rate      = hz(100),
        )
        for i in range(2)
    ],
)
```

Three claims follow, and they are the core of the whole idea:

**(a) The module definition is the firmware's HAL.** The same declaration that
tells Pathfinder "channel `ch0` is bound to interface `inputs[0]`" tells the
firmware "you must expose `ch0` at CoE `0x6000:11` as an i16 scaled by 0.1."
For a Beckhoff card the firmware is a vendor's and the declaration is a
transcription of a datasheet. For a device you build yourself, the
declaration is *generated into* the firmware: channel table, encode/decode,
transport plumbing. Same file, two directions.

**(b) The channel binding is what makes tracing possible.** `bound_to` is the
hinge. Without it a channel is just a number on a bus; with it the channel has
a location in the physical graph, and the path from that location to a tagged
component is a graph query.

**(c) Devices are not special components.** A device sits in a cabinet module
like any other component, is wired like any other component, and appears in
the BOM like any other component. "Device" is a capability, not a category.

## 6. Composite modules: hardware plus software, one boundary

The important generalisation: a module's channels do not have to be
implemented by firmware on one physical part. A module can wrap components,
harnessing, *and* a piece of software, and re-export a channel set that is
about the process rather than about the hardware.

```python
# BangBangValve.star
process_a = io("a", Process)
process_b = io("b", Process)
do        = io("do", DigitalOut24V)   # consumed from an output card
pv        = io("pv", Signal(temperature))  # a resolved signal, not a wire

tag = config("tag", str)

valve = SolenoidValve(name = "V", tag = tag, a = process_a, b = process_b)
Cable(name = "W", ITF = DigitalOut24V, A = do, B = valve.coil,
      gauge = awg(18), length = mm(1500))

device(
    kind      = "BangBangValve",
    runtime   = host("plc-1"),        # where the software actually executes
    transport = xtce(),
    subject   = valve,                # what the unbound channels are *about*
    channels  = [
        channel("setpoint", direction = "in",  unit = celsius, persist = True),
        channel("hysteresis", direction = "in", unit = kelvin, persist = True),
        channel("enable",   direction = "in",  quantity = boolean),
        channel("state",    direction = "out", quantity = enum(["off","on","fault"])),
        channel("cmd",      direction = "out", quantity = boolean,
                implements = do),      # what it drives, for traceability
    ],
    consumes  = [pv],
    behaviour = "//sw/bangbang.rs",
)
```

Notes on why this shape:

- The composite module **consumes** a lower channel (`do`) and **produces**
  higher ones. The mapping is therefore a *tree*, not a flat table: the
  telemetry export records both `A4.ch3` (raw digital output) and
  `PV-204.cmd`, with the second declared as the owner of the first.
- `subject = valve` closes a hole in the naming rule of §8. `cmd` resolves to
  a tag by tracing `do`; `setpoint`, `hysteresis`, `enable` and `state` are
  bound to no port and would otherwise fall back to
  `plc-1:bb-204.setpoint`, untagged. `subject` says which tagged component
  those channels are about. If omitted, the default is the unique tagged
  component reached by the device's bound channels, and an error if that is
  not unique.
- `runtime = host("plc-1")` gives the composite an address in the same device
  space as physical devices. Without it "device id" is meaningless for
  software-only modules, and the observability layer cannot address them
  uniformly.
- `consumes = [pv]` is a *signal* input, not a wire. This is the point where
  the graph and the software layer genuinely meet: the controller is wired to
  its actuator and *signal-bound* to its measurement, and both bindings are
  checked at evaluation time.
- The wrapped raw channel stays visible. Hiding it would break exactly the
  debugging story that motivates the whole thing. It gets marked as owned, so
  that a UI can fold it away and a supervisor can refuse manual writes to it.
- The composite owns the valve and its cable, and *consumes* the DO pair. It
  does not own the relay or the card, because those are mounted in the
  cabinet and assembly membership follows the instantiation tree (§3). A
  composite crosses assemblies through `io`, never by placing parts in them.

This is the answer to "how do I abstract a control loop as a component."
It is the same abstraction mechanism as a PCB subcircuit; the only new thing
is that one of the leaves is a program.

## 7. The device contract

For the telemetry mapping to mean anything, every device must present the same
shape, regardless of vendor or transport. That shape is:

```
device_id           stable identity in the plant address space
kind, revision      what it is
transport           ethercat | canopen | xtce-over-udp | ...
channels[]          name, direction, quantity, unit, encoding,
                    transport binding, rate, access
```

Transports differ; the abstract shape does not. A Beckhoff terminal reaches it
via CoE/PDO description, a CAN device via a DBC-equivalent, a device you write
firmware for via a generated table. **XTCE is the export format for this
contract**, not the contract itself - the telemetry dictionary, parameter
types, and containers are generated from the device declarations.

The practical demand this puts on hardware selection: a part is only a
first-class ETEE device if its channel set can be described this way. Anything
else (a 4-20 mA transmitter, a thermocouple) is not a device at all - it is a
plain component, and its software presence comes from the card that reads it.
That asymmetry is correct and should not be papered over.

## 8. The telemetry mapping

The central export. It is a table, and its rows are produced by a graph query,
not authored:

| signal | tag | quantity | dir | device_id | channel | encoding | path |
|---|---|---|---|---|---|---|---|
| `TT-101.temperature` | `TT-101` | temperature/°C | in | `ec:3` | `ch0` | i16×0.1 | `TT-101.rtd → W101 → JB-02.X1 → W204 → CAB-1.X7 → A3.inputs[0]` |
| `PV-204.cmd` | `PV-204` | boolean | out | `ec:4` | `ch3` | pdo bit 3 | `A4.outputs[3] → W301 → K12.coil ⇒ K12.contact → W302 → PV-204.coil` |
| `PV-204.setpoint` | `PV-204` | temperature/°C | in | `plc-1:bb-204` | `setpoint` | f32 | (software) |

Read in the two directions it is used:

- **Forward (design → software):** signal name from tag. Control code imports
  `PV-204.setpoint`; it never mentions `ec:4/ch3`.
- **Reverse (wire → meaning):** `(device_id, channel) → signal`. This is what
  the observability layer needs. A frame arrives on the bus; the mapping says
  which signal it is, what it means physically, and which sensor produced it,
  through which cables and pins.

Signal naming rule (proposal): `<tag>.<role>`, where `role` is the channel
name of the *owning* module, and the tag is the tagged component the channel
resolves to. Where a channel resolves to no tagged component, the signal falls
back to `<device_id>.<channel>` and is marked untagged rather than dropped -
cabinet supply monitoring is real and should not be invisible.

**This resolves the "insert a Beckhoff card" problem.** Adding a terminal to
the chain shifts every downstream device's address. Nothing breaks, because no
software artifact names an address: the telemetry mapping is regenerated, its
`device_id` column changes, its `signal` column does not. The card itself is
named by instance (`A4`) rather than by chain position; its address is
*allocated* by chain order at evaluation. The diff on a card insertion is
confined to the mapping table and the bus configuration.

## 9. Exports

A Pathfinder project evaluates to one graph and emits, per consumer:

| Export | Domain | Consumer |
|---|---|---|
| electrical netlist + link graph, per PCB assembly | electrical | schematic, PCB layout (Zener's export) |
| electrical netlist + link graph, per cabinet assembly | electrical | panel wiring diagram, panel layout, terminal plan |
| electrical netlist + link graph, per harness assembly | electrical | harness drawing, formboard |
| fluidic netlist + line schedule | fluidic | P&ID sheets, line list, isometrics |
| BOM (per module, per assembly) | all | purchasing, kitting |
| wire list / cut list / label list | electrical | harness manufacture |
| device contracts | software | firmware generation, bus configuration |
| telemetry mapping | software | observability, HMI, control HAL |
| XTCE / bus config | software | ground segment, PLC, test benches |
| test programs | all | harness testers, cabinet testers, HIL |

Note there is no "the export". Each discipline compiles the shared graph into
its own representation, which is the vision document's central claim made
concrete.

### Where Pathfinder stops and CAD starts

The line is not drawn per assembly kind and not by how hard the kind is. It
is drawn by what an attribute is a function of. **Pathfinder owns everything
that is a function of connectivity and the signals carried. CAD owns
everything that is a function of position.** That is the line Zener drew for
PCBs - parts, nets, footprints and constraints in the language, placement
and routing in KiCad - and it is the same line for a harness, a cabinet and
a skid. Applied to a harness:

| attribute | function of | owner |
|---|---|---|
| contact assignment, connector choice, gender | signals, contact count, environment | Pathfinder |
| shielding, twisting, segregation | the signal class on the interface | Pathfinder, derived by default |
| gauge | current, mechanical minimum, length | Pathfinder, with length as an input |
| which cores form a cable | endpoint pair and signal class | Pathfinder |
| loom tree, which cables share a trunk | endpoint positions | authored in Pathfinder, lengths from CAD |
| lengths, branch positions, clamps, bend radii, sleeving per run | routing | CAD |
| labels, cut list, test program | all of the above | generated |

Three rules follow.

1. **Geometry comes back as an overlay.** Pathfinder emits connectivity,
   specification and constraints (segregate analogue from switched power,
   minimum bend radius for this cable spec). CAD, or later an optimiser,
   returns positions and lengths as an overlay by instance path
   (`W-FIELD-1/W1.length`), the same mechanism as as-built data (§11, 8).
   Pathfinder generates the manufacturing documents from the union. This is
   how the line can move over time without the language noticing: when a
   solver replaces the human in CAD it produces the same overlay.
2. **Function-derived attributes are defaults, not documents.** The interface
   value already knows its signal class, so `Loop420` carries a cable spec
   and `Cable(ITF = Loop420)` takes it unless overridden. "Explicit now,
   derived later" then costs nothing: defaults get smarter, call sites get
   shorter, nothing is redesigned. The harness manufacturing document has no
   source other than Pathfinder, and no separate harness tool has to
   rediscover the signal classes to choose shielding.
3. **Geometry is never authored in Pathfinder as truth.** A length in a
   design file is an estimate with a default, marked as such. If Pathfinder
   and CAD both owned length, the drift the vision document exists to remove
   would be rebuilt on the first day.

The reason this is easy for a plant harness and less so for a vehicle
harness is only that the second row of geometry is bigger there: routing
decides branch points and EMC segregation is spatial. The overlay covers
both; the ratio of authored to derived is what differs, not the mechanism.

## 10. What evaluation should reject

- an `Rtd2Wire` connected to a `DigitalOut24V`;
- a two-conductor interface with one conductor unresolved;
- two tags resolving to one exclusive input channel;
- a channel declared `in` used as a command;
- a channel whose `bound_to` port reaches no tagged component *and* no
  explicit `untagged = True`;
- a composite module consuming a signal that does not exist or has the wrong
  quantity;
- mating two connector faces of the same gender or incompatible interface;
- a conductor whose gauge is below what its net's declared current requires;
- a fluid net whose components disagree on medium or pressure class;
- two devices allocated the same address.

Most of these are library-level rules, not kernel rules. The kernel needs
identity, ports, links, nets, interfaces, channels, and a way to attach
typed facts and validators.

## 11. Open questions

1. **Device identity vs. address.** Resolved for the netlist, still open in
   general: instances are named (`A4`), addresses are allocated. But what
   names the instance in a chain of eight identical terminals? Position is
   the only distinguishing property and is exactly what changes. Options:
   name by function (`A_RTD_TANK`), name by the first signal it carries, or
   accept positional names and accept the churn.
2. **Are interfaces nominal or structural?** `Rtd2Wire` vs. "two compatible
   conductors". Nominal catches more errors; structural composes better.
   Zener is nominal; I lean nominal with explicit adapters.
3. **How are cross-domain behaviours declared?** `coil energised ⇒ contact
   closed` and `coil energised ⇒ valve open` are needed for path tracing
   through a relay or a solenoid. A string is not enough. A small declarative
   form? A truth table? A simulation model that path tracing interrogates?
   *Proposal:* a component lists `behaviours`, each a
   conditional continuity between two of its own ports:
   `continuity(contact.a, contact.b, when = energised(coil))` for the relay,
   `passage(a, b, when = energised(coil))` for the valve. A link is the
   unconditional special case with attributes attached. Path tracing carries
   an assumed state and steps through a conditional edge only when the
   predicate holds under it; the trace output shows the edge as `⇒`. Anything
   that is not a continuity (a signal conditioner, a DC/DC) is a domain
   boundary for tracing, which is also the answer to question 4.
4. **How far does a path trace go through a component?** Through a wire,
   obviously. Through a terminal block, yes. Through a relay contact, only
   via a declared behaviour. Through a signal conditioner? Through a DC/DC?
   There is a boundary and I have not found where it is.
5. **Placement of composite-module software.** `runtime = host("plc-1")` is a
   sketch. Real systems have a scheduler, a cycle time, and ordering
   constraints between control blocks. How much of that belongs here?
6. **Where does simulation attach?** A SPICE model per electrical component
   and a hydraulic model per fluid component, with Pathfinder providing the
   topology, is the obvious shape. Whether models are components' properties
   or a parallel library is open.
7. **Signal naming collisions.** Two channels on one tag with the same role.
   Deterministic disambiguation, or an authoring error?
8. **Serial numbers, calibration, as-built.** The mapping above is a *type*
   level artifact. Per-unit data (calibration coefficients, as-built cable
   lengths) has to attach somewhere without forking the design.
   *Proposal:*
   an **overlay by instance path**. An as-built file names the base design
   and a map from instance paths (`CAB-1/A_RTD`, `W-FIELD-1/W2`) to attribute
   deltas and per-unit facts; everything not named is inherited. The diff of
   that file is the work order. Open inside the proposal: derived values
   freeze where they were derived, so either patterns re-evaluate under the
   overlay or overlays are restricted to leaf attributes.

9. **Harness design automation.** Can end-to-end connectivity be specified
   first, with harness definitions choosing only connectors and bundle
   structure? Which allocations can be derived, and which physical routing
   decisions must remain explicit?

## Comparison notes

- **Versus an HDL:** Pathfinder is structural, like an HDL's netlist layer, but
  there is no behavioural layer - behaviour lives in firmware and in
  simulation models. What an HDL does not have is domains, tags, and a
  software address space.
- **Versus a HAL:** a HAL is what Pathfinder *emits*, not what it is. The
  usual HAL is written by hand against a board that exists; here it is derived
  from the design that produced the board.
- **Versus Zener:** Zener is Pathfinder restricted to one domain, with no
  channels and no tags. Everything above is meant to be a superset that a
  Zener project would still be valid in.

## Language choice

Starlark for authoring: hermetic, deterministic, familiar, and an existing
Rust implementation. Rust for evaluation, because the same graph needs to be
consumed by edge control software and by web visualisation, and one
implementation should serve both.
