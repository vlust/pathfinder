# 07 · Output card, relay, valve

**Stresses:** continuity that exists only in a state: a relay contact, a
normally-closed contact, a hand valve, a blown fuse. Not planned for v2. The
point is to see what slot v2 must leave so this fits later without a new
record type.

## Hardware

EL2008 output 1 drives the coil of an interface relay K12. K12's normally-open
contact switches +24 V onto the coil of FV-201. The same drawing has the hand
valve HV-001 in the gas line.

## Authoring

```python
Relay = ComponentType("hardware.Relay1CO",
    pins = {"A1": Net, "A2": Net, "11": Net, "12": Net, "14": Net},
    nets = [
        {"ports": ["11", "12"], "when": {"not": {"energised": ["A1", "A2"]}}},   # NC, closed as shipped
        {"ports": ["11", "14"], "when": {"energised": ["A1", "A2"]}},            # NO
    ])

HandValve = ComponentType("hardware.IsolationValve",
    pins = {"a": Line, "b": Line},
    nets = [{"ports": ["a", "b"], "when": {"state": "open"}}])

Fuse = ComponentType("wago.2002-1611", pins = {"p1": Net, "p2": Net},
    nets = [{"ports": ["p1", "p2"], "when": {"not": {"state": "blown"}}}])

# the sheet
k12 = Relay("K12", A1 = do.out1, A2 = pc_0v, 11 = pc_24v, 14 = coil_feed)
NormallyClosedSolenoid("FV-201", A1 = coil_feed, A2 = pc_0v, a = …, b = …)
```

A net written as a bare list is unconditional. A net written as a dict may
carry `when`. That is the whole extension: **one optional field on a
component-owned net.** The kernel does not interpret the expression; it only
knows whether a net has one.

## Records

```jsonc
{"id": "plant/CAB-IO/K12/net:no", "owner": "plant/CAB-IO/K12", "domain": "electrical",
 "ports": ["plant/CAB-IO/K12:11", "plant/CAB-IO/K12:14"],
 "when": {"energised": ["A1", "A2"]}}
```

## Derived

**Nodes** (kernel): conditional nets are not followed. The node derivation
as decided, "follow every net", becomes "follow every unconditional
net". The outputs: one node for the K12 coil circuit (out1, K12:A1), one for
the valve coil feed (K12:14, FV-201:A1), and +24 V stays on K12:11. Tracing
"what does out1 drive" answers "the coil of K12", which is the copper truth.

**Nodes under assumptions** (a derivation with a parameter, library level):
given `{K12: energised}`, the NO net is followed and K12:14 joins +24 V.
Given `{HV-001: open}`, the GN2 supply volume extends to the regulator. This
is the "which valves isolate the tank" question of design 10 and the "what is
live when this output is on" question of a commissioning checklist.

**Actuation path** (the vision document's `⇒`): out1 ─ W ─ K12 coil ⇒ K12
contact ─ W ─ FV-201 coil. A derivation that steps from a net's `when`
ports to the net's own ports. The telemetry mapping of design 08 needs this
to say that EL2008 channel 1 is about FV-201, not about K12.

**Default state.** The fuse joins its points unless blown, the NC contact
joins unless energised, the NO contact joins only when energised, the hand
valve joins only when open. The rule from design 02 holds: the unconditional
view is the as-shipped, de-energised state, and `when` says what changes it.

## What v2 must leave open

- A component-owned net may carry an opaque `when`. In v2 the field is
  reserved and rejected if present, so no v2 graph has one.
- Node derivation is defined as following unconditional nets, which is the
  same thing in v2 and stays true later.
- Nothing else. No new record, no port in a new domain, no behaviour aspect.
  The relation between a relay's coil and its contact is expressed by the
  contact's net naming the coil's ports, inside one component.

## Verdict

Fits. The slot costs one reserved field and one word in the node definition.
The kernel still never interprets a condition; the library that evaluates
assumptions does.
