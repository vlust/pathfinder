# Relay, solenoid valve and hand valve

Continuity that exists only in a state, as paper design 07 drew it. Output 1
of the card K1 drives the coil of the interface relay K12. K12's normally
open contact switches +24 V onto the coil of the fill valve FV-201. The gas
line runs from the supply through the hand valve HV-001, fitted closed, and
FV-201 to the vessel.

```sh
pathfinder/target/debug/pf check examples/relay-valve/plant.star
pathfinder/target/debug/pf netlist examples/relay-valve/plant.star --domain fluidic \
    --assume plant/HV-001.open=true --assume plant/FV-201.energised=true
```

## What is joined, and when

A relay's contacts, the hand valve's seat and the fill valve's seat are nets
with a condition (`@pf/conditions.star`):

| Part | Net | Joined when |
| --- | --- | --- |
| K12 | 11 to 12 | `Not(energised("A1", "A2"))` |
| K12 | 11 to 14 | `energised("A1", "A2")` |
| FV-201 | a to b | `energised("A1", "A2")` |
| HV-001 | a to b | `state("open")`, fitted `open = False` |

The kernel stores a condition and never reads it. A **node** is what is
always joined, so no node crosses a contact or a valve: tracing output 1
reaches the relay's coil and stops, which is the copper truth.

What is joined **in a state** is derived. A state is what each part is
unless told otherwise: a coil is de-energised, and a declared state is the
instance's attribute, here HV-001's `open = False`. `pf netlist --assume
PATH.STATE=BOOL` gives the nodes in another state, and `--assume shipped`
the as-shipped one.

Each coil's **actuation** is in the build's `derived.actuations`: K12's coil
closes 11 to 14 and opens 11 to 12, and FV-201's coil closes its seat. A
trace from an output to the load it switches steps through these.

## Requirements in a state

`require("connected", ...)` and `require("isolated", ...)` take
`assume = [Assume(part, state = value), ...]` and are checked in that state.
`pf check` passes all six:

- As built, the supply is isolated from the vessel and +24 V from the valve
  coil.
- With K12 energised, +24 V reaches the valve coil, and output 1 still does
  not: the output drives the relay, and the relay switches the valve.
- With HV-001 open and FV-201 energised, gas reaches the vessel; with the
  hand valve still closed, it does not.

The pressure regulator in the stand examples is the fluidic counterpart of a
fuse: gas flows through it, so its inlet and outlet are one node, and the
pressure differs, so they are two potentials.
