# Pathfinder showcase: STAND-1

A deliberately fictional, non-compiling project. Nothing in it runs; every
file is written as if Pathfinder existed exactly as `../../pathfinder.md`
describes it, so the language and the features can be looked at, argued
with, and disliked in the concrete. Syntax is Zener's wherever Zener has an
answer (`io`, `config`, `Net`, `interface`, `Module`, `Component`, `load`,
`Part`, `Board`); everything else is the minimum ETEE needs on top.

It models a small GN2 tank pressurisation stand, chosen because it is the
smallest thing that has all the seams at once: a P&ID, a control cabinet, a
field harness, a junction box, a PCB with our own firmware, a vendor I/O
chain, a control loop, and an as-built unit.

```
process     GN2 ─ HV-001 ─ PR-100 ─ FV-201 ─ TK-100 ─ VV-202 ─ VENT
                                        │       ├ PT-101 (4-20 mA)
                                        │       └ TT-101 (Pt100)
electrical  CAB-1 ══ W-FIELD-1 ══ JB-1 ──┬── W101 ── TT-101
             │ EK1100 ─ EL3202 ─ EL3052 ─ EL2008     ├── W102 ── PT-101
             │ PLC-1 (EtherCAT + CAN master, runtime plc-1)   ├── W103 ── FV-201   (inside PB-201)
             │ VDB-1 (our PCB, CANopen, generated firmware)   └── W104 ── VV-202
software    PB-201 PressureBangBang on plc-1: consumes PT-101.pressure, owns FV-201.cmd
            sequence.rs: imports FV-201.*, PT-101.*, TT-101.*, VV-202.* by tag
```

## Where to start

1. `plant.star`: the whole plant in one file, all domains. Read it first.
2. `generated/telemetry.md`: the artifact everything exists to produce.
3. `control/PressureBangBang.star`: hardware and software behind one boundary.
4. `devices/ValveDriverBoard/ValveDriverBoard.star`: one file read as a PCB
   *and* as a firmware HAL.
5. `asbuilt/STAND-1-002.star`: what reality did to unit 002.

## Files

| path | what it shows |
|---|---|
| `pathfinder.toml` | workspace, dependencies, export map |
| `plant.star` | P&ID + field wiring + control, one module, no discipline folders |
| `lib/interfaces.star` | interfaces are values; domain follows from net type (`Net`, `Line`, `Signal`); each carries the cable spec its signal class implies |
| `lib/Cable.star` | a cable is a *generic module over an interface* that evaluates to a component with segments; gauge and shield default from the interface, length is `geometry(...)` |
| `lib/wiring.star` | `wire()` and the `relay_output()` pattern (DO card + relay + wiring, from the vision doc) |
| `parts/*.star` | leaf components; each spans the domains it physically spans and declares its cross-domain behaviour |
| `devices/EL3202.star`, `EL3052.star`, `EL2008.star` | vendor devices: `device()` blocks transcribed from datasheets |
| `devices/Ipc.star` | the runtime host; software-only modules get their address from it |
| `devices/ValveDriverBoard/` | our own device: schematic, `Board()`, `device()` and the handwritten half of its firmware |
| `cabinet/CAB-1.star` | the cabinet drawing as a module: PSU, EtherCAT chain, relays, terminals, bulkhead; declares `Cabinet()` |
| `harness/W-FIELD-1.star` | a harness with its own boundary: two faces, four cables, a splice; declares `Harness()` |
| `field/JB-1.star` | junction box; its io is on both sides of the box; a small `Cabinet()` |
| `geometry/STAND-1.star` | the routing overlay CAD wrote back: lengths, branch points, clamps. The line between Pathfinder and CAD, as a file |
| `control/PressureBangBang.star`, `bangbang.rs` | composite module and its control law, written against generated channels |
| `control/sequence.rs` | handwritten application code; names only signals |
| `asbuilt/STAND-1-002.star` | overlay by instance path: as-built lengths, serials, calibration, a field-added probe |
| `generated/telemetry.md` | the mapping: signals, device ids, encodings, owners, and the full pin-level path of each |
| `generated/devices.json` | the uniform device contract, two devices on two transports |
| `generated/vdb/hal.rs`, `generated/signals.rs` | firmware HAL and control-side signal types, both derived |
| `generated/tests/W-FIELD-1.md` | a harness acceptance test derived from the harness module alone |
| `generated/lines.md` | the fluidic line list and node set |

## The language, in the order the ideas are load-bearing

**1. One graph, several domains.** `SolenoidValve.star` has `coil` (electrical)
and `a`, `b` (fluidic). `Pt100Probe.star` has `rtd` and `well`. Nothing in
`plant.star` is sorted by discipline; the *exports* are. There is no edge
between domains to cut, so `generated/lines.md` is a separate netlist and
`generated/telemetry.md` is not.

**2. Nets are authored, nodes are derived, segments are real.** `Net()` is
Zener's: zero-length, pass it to pins. A `Cable` or a `Tube` is a component
whose `segment(a, b, ...)` joins the nets at its ends into one *node* and
carries gauge, length, colour, DN. That is the only reason the path column
in the telemetry mapping exists: a flat netlist would have collapsed
`TT-101:1 … A_RTD:1` into one name and thrown away the fourteen hops between.

**3. Port handles are nets.** `Tube(a = pr100.outlet, b = pb201.a)` and
`Cable(A = tt101.rtd, B = jb.rtd)`: a port not given a net gets a fresh one,
and `inst.port` is that net. This is what makes the P&ID and the harness
authorable by people who think in equipment. It is plain Zener net-passing
underneath.

**4. Cables are used like interfaces and evaluated as components.**
`lib/Cable.star` is a module with `ITF = config(...)`, `A = io("A", ITF)`,
`B = io("B", ITF)`, and one `segment` per field. Attributes are per core,
the harness is testable in isolation, and the shield is a conductor with a
place to land.

**5. Continuity is declared, never assumed.** `Relay.star`:
`continuity(contact.a, contact.b, when = energised(coil))`. `SolenoidValve.star`:
`passage(a, b, when = energised(coil))`. `Tank.star`: unconditional segments
between nozzles. `EL2008.star`: every output's return is the terminal's 0 V,
declared as a segment. A trace steps across `⇒` only under an assumed state.

**6. Devices are modules that declare channels.** `EL3202.star` is a
datasheet transcription: `channel("ch0", bound_to = inputs[0], quantity =
temperature, encoding = fixed_point("i16", 0.1), binding = pdo(...))`. The
card does not know what it reads; `EL3052.star` reports *current*, and the
transmitter's `measure(scale = linear(mA(4, 20), bar(0, 60)))` is what turns
it into bar, composed in the mapping.

**7. A module definition is the firmware's HAL.** `ValveDriverBoard.star` is
a PCB (parts, `Board()`, net ties, connectors) and a `device()` whose
channels say `implements = drivers[i].in_`. `generated/vdb/hal.rs` is what
the firmware build reads; `firmware/src/main.rs` is the handwritten
remainder and names no pin. The electrical trace of `VV-202.cmd` ends at
`U1.PA0`.

**8. Modules cross the seam.** `PressureBangBang.star` contains the tagged
valve, its cable and the control law, consumes a DO pair and a signal, and
publishes five channels on `plc-1`. `subject = valve` gives the unbound
channels their tag; `implements = do` marks `cmd` as the owner of the raw
`ec:4/ch0` underneath, which stays visible in the mapping.

**9. Signals are named by tag, resolved by graph.** `<tag>.<role>`, where the
role comes from the `measures`/`actuates` declaration on the tagged
component or from the owning module's channel name. `control/sequence.rs`
imports `FV_201.setpoint`; `generated/signals.rs` is the only place that
name meets a device id. `can:0x21.vbus` shows the untagged fallback: real,
visible, not about any tag.

**10. The mapping is a table with a tree in it.** `generated/telemetry.md`.
Forward for control code, backward for the observability layer, and the
path column for the harness browser and the field technician.

**11. As-built is an overlay.** `asbuilt/STAND-1-002.star` amends the base
design by instance path (`W-FIELD-1/W2`, `CAB-1/A_RTD`) and *adds* a probe
with all four things reality had to do to make it exist. The diff of that
file is the work order. The derived-value freezing caveat is stated in the
file where it bites.

**12. Assemblies are declared, and they are the unit of view.** `Board()` in
`ValveDriverBoard.star`, `Cabinet()` in `CAB-1.star` and `JB-1.star`,
`Harness()` in `W-FIELD-1.star`, `Skid()` in `plant.star`. Domain cannot
tell a PCB from a cabinet from a harness (all electrical); the assembly
declaration does. It is a hard boundary in the viewer (a box with its faces
from outside, a different drawing convention inside), the BOM roll-up
level, the test unit, and the thing that has a layout file. Modules without
one, like `PressureBangBang`, are sheets: soft boundaries in whatever
convention encloses them. Membership follows the instantiation tree, which
is why PB-201 consumes the cabinet's DO pair instead of owning the relay.

**13. Geometry comes back as an overlay.** `geometry/STAND-1.star` is what
CAD wrote after routing: lengths, branch points, clamp positions, keyed by
instance path, applied before any as-built file. Everything that is a
function of the signal (gauge, shield, twisting, segregation) is a default
on the interface and never leaves Pathfinder; everything that is a function
of position is `geometry(...)` and never becomes truth in Pathfinder. The
harness manufacturing documents have one source. When a solver replaces the
routing step it writes the same file.

## Queries the graph answers

Everything below is a graph query over the evaluated design; none of it is
authored. The CLI is imaginary; the questions are the ones that come up on
the shop floor.

```
$ pf trace TT-101.temperature
  ec:2/ch0  i16×0.1 °C
  TT-101:1,2 → W101 → JB-1.X2:1,2 → … → JB-1.X1:1,2 ⇄ W-FIELD-1.X2:1,2 → W-FIELD-1.W1 → W-FIELD-1.X1:1,2
    ⇄ CAB-1.X10:1,2 → … → CAB-1.X1:1,2 → … → A_RTD:1,2

$ pf trace --from ec:4/ch0             # backwards: a bit on the bus, what is it
  FV-201.cmd   owned by PB-201 (plc-1)   A_DO:1 → K1.A1 ⇒ K1:14 → … → FV-201:1

$ pf trace FV-201.cmd --through fluidic
  … → FV-201.coil ⇒ FV-201.a→b : node F3 ⇒ node F4 {TK-100, PT-101, TT-101, VV-202.a}

$ pf isolate --unplug W-FIELD-1
  loses: TT-101.temperature, PT-101.pressure, FV-201.cmd (and PB-201 → fault), VV-202.cmd
  keeps: FV-201.setpoint, FV-201.hysteresis, FV-201.enable, FV-201.state, can:0x21.vbus

$ pf export tests //harness/W-FIELD-1.star --tester han-12-bench --unit STAND-1-002
  → generated/tests/W-FIELD-1.md, lengths and spare contacts per the overlay

$ pf diff main..insert-el3062 --export telemetry
  device_id  ec:3 → ec:4 (A_AI), ec:4 → ec:5 (A_DO)      # a terminal was inserted
  signal     (no change)
  path       (no change)
  control/sequence.rs  (not rebuilt)

$ pf bom //cabinet/CAB-1.star            # per module, per assembly
$ pf export wirelist //cabinet/CAB-1.star
$ pf export xtce //plant.star            # from generated/devices.json, not from anything hand-written
```

## What evaluation rejects, on this plant

- `Cable(ITF = Rtd2Wire, A = tt101.rtd, B = jb.do[0])`: interface mismatch at the call site.
- `Tube(a = pr100.inlet, b = tk100.N1)`: PN250 fitting and PN40 fitting on one node.
- `Signal("PT-101.temperature")` in `plant.star`: no such signal; PT-101 measures pressure.
- Two probes on `A_RTD.inputs[0]`: two tags resolving to one exclusive input channel.
- `FV_201.cmd.write(true)` from `sequence.rs` while `FV_201.enable` is true: refused, the channel is owned.
- `FieldHarness(cab = cab.x10, jb = cab.x10)`: two male connectors on one face.
- `EL2008(supply = field_sup)` with `F1` rated 2 A and eight 0.5 A outputs on: a library rule, not a kernel rule, and it warns rather than fails.
- A channel whose `bound_to` reaches no tag and lacks `untagged = True`: error, so cabinet monitoring is opted into, not forgotten.

## Assumed standard library (`@pf`)

`quantities` (units and quantity kinds), `transport` (`ethercat`, `canopen`,
`xtce`, `pdo`, `coe`, `od`, encodings, `host`, `runtime`, `vendor`,
`generated`), `behaviour` (`continuity`, `passage`, `energised`, `manual`),
`ethercat.chain` (address allocation, backplane wiring), `fluidic.Boundary`,
`assembly` (`Board`, `Cabinet`, `Harness`, `Skid`), `harness` (`CableSpec`,
`segregate`), and generics `Wire`, `Connector`, `Terminals`, `Fuse`,
`NetTie`, `Splice`. None of these is interesting; all of them are ordinary
modules. The one new declaration form is `geometry(name, unit)`: a `config`
whose authored value is an estimate and whose truth is expected from an
overlay.

## What this example deliberately does not settle

- Whether `Tank.star`'s `ports = {n: io(n, Line) for n in nozzles}` (io
  declared in a loop, driven by config) should be legal. Zener says no.
- Whether `add()` in an overlay should be able to reach *inside* a module
  (`CAB-1/W_SPARE`) or only its io. The file does it; it may be wrong.
- Whether patterns like `relay_output` are library work or plant work (see
  the Pkl comparison in `../pathfinder-dream-pkl/README.md`).
- Whether an interface field that is not a net (`cable = CableSpec(...)`) is
  the right place for signal-class defaults, or whether that wants a
  separate `signal_class` value the interface references.
- How `Cabinet(rails = ...)` should split: the assignment of devices to rails
  is arguably intent (Pathfinder), their order and position on the rail is
  geometry (overlay). The file puts both in the declaration.
- Naming of terminals in a chain (`A_RTD`, `A_AI`, `A_DO`): the example
  names by function and accepts that a second RTD card needs a better name.
- How much of the runtime (cycle, ordering) belongs in `device(runtime = ...)`.
