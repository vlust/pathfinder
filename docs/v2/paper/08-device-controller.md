# 08 · EL3204 as a device, with a bang-bang controller

**Stresses:** the software seam the vision is built on: a channel bound to
pins, a signal named after the tagged component it reaches, a telemetry
mapping derived rather than written, and a module that mixes hardware and a
program. Not for v2. The question is whether it fits the three records.

## Hardware and software

The cabinet of design 02. EL3204 channel 1 reads TT-101 through X1, W101.
EL2008 output 1 drives FV-201 through K12 (design 07). A temperature
controller runs on the PLC: it reads the temperature signal, compares with a
setpoint, and writes the output.

## Authoring

Software is a domain. A channel is a port in it; a signal is a net in it; a
device is a component with ports in two domains, as a solenoid valve has
ports in two domains.

```python
EL3204 = ComponentType("beckhoff.EL3204",
    pins = {"ch1_p": Pin("1", Net), "ch1_n": Pin("2", Net), …,
            "ch1": Pin("ch1", Signal), "ch2": Pin("ch2", Signal), …},        # Signal = net(domain = "software")
    device = {"transport": "ethercat",
              "channels": {"ch1": {"bound_to": ["1", "2"], "direction": "in",
                                   "quantity": "temperature", "unit": "degC",
                                   "encoding": {"int": 16, "scale": 0.1}, "binding": {"coe": [0x6000, 0x11]}}, …}})

EL2008 = ComponentType("beckhoff.EL2008", …,
    pins = {…, "out1_ch": Pin("ch1", Signal), …},
    device = {"channels": {"ch1": {"bound_to": ["1"], "direction": "out", "quantity": "bool"}}})

Controller = ComponentType("sw.BangBang",
    pins = {"pv": Signal, "cmd": Signal, "setpoint": Signal, "state": Signal},
    device = {"runtime": "plc-1", "program": "//sw/bangbang.rs",
              "channels": {"setpoint": {"direction": "in", "unit": "degC"}, "state": {"direction": "out"}}})

# cabinet.star
rtd = EL3204("K2", ch1_p = …, ch1_n = …)              # ch1 is left unconnected: a fresh software net
outputs = EL2008("K4", …)
tc = Controller("TC-101", pv = rtd.ch1, cmd = outputs.out1_ch)
```

Nothing names a signal. `rtd.ch1` is a handle to a fresh net in the
software domain, exactly as `probe.p` is a handle to a fresh electrical net.

## Records

```jsonc
{"id": "plant/CAB-IO/K2:ch1", "instance": "plant/CAB-IO/K2", "name": "ch1",
 "domain": "software", "net": "plant/CAB-IO/net:K2.ch1"}
{"id": "plant/CAB-IO/TC-101:pv", "instance": "plant/CAB-IO/TC-101", "name": "pv",
 "domain": "software", "net": "plant/CAB-IO/net:K2.ch1"}
{"path": "plant/CAB-IO/K2", "kind": "component", "type": "beckhoff.EL3204",
 "aspects": {"device": {"channels": {"ch1": {"bound_to": ["1", "2"], …}}}}}
```

The `device` aspect's `bound_to` names ports in another domain of the same
component. The kernel stores it unread. Invariant 3 ("a net never mixes
domains") is untouched, because `bound_to` is not a net.

## Derived, by a device crate

**Signal naming.** For each channel: take its bound ports, take their
electrical node, find the tagged components on it, excluding the device
itself. K2 ch1 → pins 1, 2 → node → TT-101. Signal: `TT-101.temperature`.
K4 ch1 → pin 1 → node → K12 (coil). Through design 07's actuation path →
FV-201. Signal: `FV-201.cmd`. Untagged resolution falls back to
`K2.ch1` and is reported, never dropped.

**Telemetry mapping**, the central export, as rows:

| signal | tag | quantity | dir | device | channel | encoding | path |
|---|---|---|---|---|---|---|---|
| TT-101.temperature | TT-101 | temperature °C | in | K2 (ec:2) | ch1 | i16 × 0.1 | TT-101 ─ W101 ─ X1.1/X1.2 ─ W-T1/W-T2 ─ K2:1/2 |
| FV-201.cmd | FV-201 | bool | out | K4 (ec:4) | ch1 | pdo bit 0 | K4:1 ─ W ─ K12:A1 ⇒ K12:14 ─ W ─ FV-201:A1 |
| TC-101.setpoint | FV-201 | temperature °C | in | plc-1 | setpoint | f32 | (software) |

**HAL export** for a device you build yourself: the `device` aspect read
the other way round, a table of channels with encoding and transport binding.
For Beckhoff it is a transcription of a datasheet; nothing derives it.

**The controller's reach.** TC-101's `pv` port is on K2's ch1 net; its
`cmd` port is on K4's ch1 net. Software-domain nodes are those two nets, one
producer each (a rule the device crate checks, not the kernel). The
controller is "wired" to its sensor and actuator through the software domain
only, and its physical reach is found by crossing from the software net to
the card's channel, then from the channel's `bound_to` into copper. Two
hops, both already representable.

**Composite module.** A `BangBangValve.star` that contains the valve, the
cable, and TC-101 and declares `setpoint = io("setpoint", Signal)` is an
ordinary module with an io in the software domain. The raw K4 channel stays
visible underneath, which is what the vision asked for.

## Verdict

Fits without a kernel change: one more domain string, ports and nets in it,
one `device` aspect, one derivation crate. The one place it leans on design
07 is the actuation path through K12, which is the conditional net. What it
does **not** need is a channel record, a signal record, a device record, or
a binding record in the IR. v1's design notes (§2) predicted this and the
three-record kernel confirms it.
