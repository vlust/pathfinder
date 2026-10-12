# 10 · A GN2 skid as a P&ID, with a line list

**Stresses:** the fluidic domain under the same three records; pipes as
components and tees as n-ary nets; a tank as one volume with several
nozzles; what a line list export needs; isolation as a derived answer.

A caveat up front: neither of us has drawn many P&IDs in practice. This
design uses the conventions as understood from ISA-5.1-style drawings (tags
by function and loop number, line numbers per run, a line list with size,
class, medium). Treat the P&ID-specific claims as hypotheses to check with
someone who does this daily.

## Hardware

```
GN2 ─L-001─ HV-001 ─L-002─ PR-100 ─L-003─ T-1 ─L-004─ FV-201 ─L-005─ TK-100 ─L-006─ VV-202 ─L-008─ VENT
                                           │                       │
                                         L-007                   PT-101 (on nozzle N2)
                                           │                     TT-101 (in well 1)
                                         PSV-1 ─L-009─ VENT
```

## Authoring

```python
Pipe = ComponentType("hardware.Pipe", pins = {"a": Line, "b": Line}, nets = [["a", "b"]],
    attributes = {"dn": Attribute(DN), "pn": Attribute(bar), "length": Attribute(mm),
                  "medium": Attribute(str), "material": Attribute(str)})
Tee = ComponentType("hardware.Tee", pins = {"1": Line, "2": Line, "3": Line}, nets = [["1", "2", "3"]])
HandValve = ComponentType("hardware.IsolationValve", pins = {"a": Line, "b": Line}, nets = [])
Regulator = ComponentType("hardware.PressureRegulator", pins = {"inlet": Line, "outlet": Line}, nets = [])
Tank = ComponentType("hardware.Tank", pins = {"N1": Line, "N2": Line, "N4": Line, "well1": Line},
    nets = [["N1", "N2", "N4"]])            # one volume; the well is a closed pocket
Relief = ComponentType("hardware.PSV", pins = {"in": Line, "out": Line}, nets = [])

gn2 = GasSupply("GN2-SUPPLY", port = Line("supply"), pressure = bar(200))
hv = HandValve("HV-001", a = gn2.port, b = Line("hv_out"))
reg = Regulator("PR-100", inlet = hv.b, outlet = Line("reg_out"), outlet_pressure = bar(30))
Pipe("L-001", a = gn2.port, b = hv.a, dn = DN(10), pn = bar(250), length = mm(1500), medium = "GN2")
…
t1 = Tee("T-1", 1 = Line("t_in"), 2 = Line("t_out"), 3 = Line("t_psv"))
Pipe("L-003", a = reg.outlet, b = t1[1], dn = DN(6), pn = bar(40), …)
Pipe("L-004", a = t1[2], b = fv.a, …)
Pipe("L-007", a = t1[3], b = psv.in, …)
tank = Tank("TK-100", N1 = Line("tank_in"), N2 = Line("tank_pressure"), N4 = Line("tank_out"), well1 = Line("well"))
PressureTransmitter("PT-101", tag = "PT-101", process = tank.N2, p = …, n = …)      # close-coupled: no pipe
Pt100Probe("TT-101", tag = "TT-101", well = tank.well1, p = …, n = …)
Skid("STAND-1")
```

The only change from `examples/stand-1` is that the tank declares its volume
as a net and the tee exists. A pipe is the fluidic wire: a component with
two ports, one net and attributes, which is the same shape as a hook-up
wire, and it has identity (a line number) for the same reason.

## Records

Fluidic ports, fluidic nets, some owned by components. The tank's net is three ports;
the tee's is three. Nothing in the kernel knows which domain it is looking
at beyond the string.

## Derived

**Nodes** in the fluidic domain are connected volumes between things that do
not join their ports:

| Volume | Members | Bounded by |
|---|---|---|
| supply | GN2:port, L-001, HV-001:a | HV-001 |
| intermediate | HV-001:b, L-002, PR-100:inlet | HV-001, PR-100 |
| regulated | PR-100:outlet, L-003, T-1, L-004, FV-201:a, L-007, PSV-1:in | PR-100, FV-201, PSV-1 |
| tank | FV-201:b, L-005, TK-100 (N1, N2, N4), PT-101:process, L-006, VV-202:a | FV-201, VV-202 |
| vent | VV-202:b, L-008, PSV-1:out, L-009, VENT | |

"What pressure does PT-101 see" is the tank volume. "Which valves isolate the
tank" is the set of non-joining components with a port in the tank volume and
a port outside it: FV-201 and VV-202. With design 07's conditional nets, the
same query under `{FV-201: open}` merges the regulated and tank volumes and
answers "PR-100 sets the pressure".

**Line list** (a process crate): every `hardware.Pipe` instance, with its
attributes, and its from and to derived as the other component on each
port's net.

| Line | From | To | DN | PN | Medium | Length |
|---|---|---|---|---|---|---|
| L-001 | GN2-SUPPLY | HV-001 | 10 | 250 | GN2 | 1500 |
| L-003 | PR-100 | T-1 | 6 | 40 | GN2 | 600 |
| L-007 | T-1 | PSV-1 | 6 | 40 | GN2 | 300 |

A spec break (PN250 to PN40 across the regulator) is two pipe components,
naturally. A spec break with no equipment at it is two pipes on one net, and
the net is the weld or fitting, which has no line number, so it is a net.

**Instruments on lines.** PT-101 close-coupled to a nozzle is its process
port on the nozzle's net, no pipe. An impulse line would be a pipe
component. TT-101 in a thermowell is on the well's net, and the well is not
in the tank's net, so the probe is correctly not in the tank volume.

**Cross-domain components.** FV-201 has fluidic ports and a coil in the
electrical domain; the kernel keeps them apart; "coil energised ⇒ a joined to b"
is design 07's conditional net with `when` naming ports in the other
domain. No further mechanism.

## Verdict

Nothing new. The domain string, the n-ary net and the pipe-as-component
rule covered it, and isolation analysis fell out of the node derivation. The
open questions are P&ID practice, not the kernel: line numbering convention,
how the line list wants line classes, and whether fittings ever need identity.
