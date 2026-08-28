# Pathfinder dream project

This directory is an intentionally fictional, non-compiling project. Its job is
to make Pathfinder concrete enough to criticize. The syntax borrows ideas from
Rust, Starlark, and hardware description languages, but none of it is a proposal
for the final language.

The project models two things:

1. A two-wire temperature sensor connected through a terminal strip and cable
   to a Beckhoff RTD input.
2. A reusable battery switching circuit in which a Beckhoff digital output
   drives a relay whose dry contact closes a battery switching line.

The important boundary is this:

```text
application software                 physical design
--------------------                 ---------------
plant.temperature("T-101")  <-----  resolved graph  <----- sensor/cables/I/O
plant.command("BAT-1.enable") <----  resolved graph  <----- relay/cables/I/O
          stable names                    generated bindings
```

Application software imports names derived from plant intent. It does not know
that `T-101` currently uses `EL3202.channel[0]`, or that `BAT-1.enable` currently
uses `EL2008.channel[3]`. Rewiring changes generated bindings, not control logic.

## Files

- `catalog.star` defines reusable part types and typed interfaces.
- `patterns.star` defines topology-producing functions such as a battery switch.
- `plant.star` instantiates the actual plant and connects it.
- `generated/resolved.json` illustrates a compiler-neutral connectivity IR.
- `generated/plant_hal.rs` illustrates generated software bindings.
- `control.rs` is handwritten application code using the generated HAL.

## A possible mental model

Pathfinder source evaluates to a graph:

- a **component instance** is a node;
- a **port** is a typed connection point on a node;
- a **net** joins electrically equivalent ports;
- an **interface** is a named bundle of ports with compatibility rules;
- a **pattern** is an ordinary function which creates nodes and edges;
- a **channel** anchors part of the physical graph to an addressable software
  endpoint;
- a **tag** anchors another part of the graph to plant intent;
- a **signal** exists only when a valid path connects a tag endpoint to a
  compatible channel endpoint.

Fluid, electrical, mechanical, and software ports can live on one component,
but they remain distinct types. A temperature probe can therefore be attached
to pipe `P-100` through a process interface while its RTD wires participate in
the electrical graph.

## What validation could mean

Evaluation should reject at least:

- connecting an RTD pair to a digital-output interface;
- leaving one conductor of a two-wire interface unresolved;
- resolving two plant tags to one exclusive input channel;
- using an output channel as a measured value;
- declaring two stable software names for one tag accidentally;
- exceeding voltage, current, wire gauge, or isolation constraints carried as
  attributes.

Not every attribute needs to be understood by the core. Libraries can introduce
domain-specific attributes and validators. The graph kernel only needs identity,
ports, connections, interfaces, and a way to attach typed facts.

## Questions this example deliberately leaves open

- Are interfaces nominal (`Rtd2Wire`) or structural (two compatible conductors)?
- Is `connect(a, b)` always a net, or can a connection itself be a first-class
  cable/contact/conversion edge?
- Should tags be component identity, endpoint identity, or a separate plant
  ontology linked to components?
- Should the HAL be generated source, a runtime manifest, or both?
- How much path interpretation belongs in Pathfinder versus component-library
  rules (for example, knowing that a relay coil controls its contact)?

Those are useful design experiments. The examples choose answers only so that
something complete can be inspected.
