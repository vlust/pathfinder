# Module boundary interfaces

Status: declarations, graph foundation, and the viewer's boundary read model are
implemented. Assembly draws each module's access points and physical harness
bundles; the inspector reads their contacts. Detailed authored layouts and scoped
BOM and Validation are also available. Remaining viewer work is tracked in the
[decision inventory](../work/README.md).

`io(...)` defines a module's logical connections. `endpoint(...)` identifies a
reusable group of physical contacts. `expose(...)` associates existing IO with
external access. These declarations work on any module, including cabinets,
harnesses, and boards, without creating hardware, nets, or continuity.

## Assembly authoring

Keep existing component construction, wiring, and pin allocations. Add one
declaration for each externally accessible interface:

```python
field = io("field", Field)
# Instantiate and wire X10 as usual.
expose("field", at = "X10.face")
```

The standard generic connector already defines `face` and `back` contact groups.
The shared terminal strip defines `a` and `b`, including spare terminals. Shared
lead ends define `b`, bound to the ferrules' lead contacts. The assembly need not
repeat their pin assignments.

| External access | Declaration |
| --- | --- |
| Cabinet or PCB connector | `expose("field", at = "X10.face")` |
| Externally accessible terminals | `expose("field", at = "X2.a")` |
| Cabinet wire entry, terminating on internal terminals | `expose("field", at = "X2.a", kind = "entry")` |
| Harness leads with ferrules | `expose("field", at = "E1.b")` |
| Open leads without recorded terminations | `expose("field", kind = "leads")` |
| Entry without recorded terminations | `expose("field", kind = "entry")` |
| Explicit generic access | `expose("field")` |

An entry remains an entry even when its contact table resolves to internal
terminals. Missing physical metadata stays unspecified; it does not imply leads
or a connector. IO without `expose` remains valid and available to the existing
viewer through logical Connectivity. Assembly uses explicit exposures to draw
physical access without inventing hardware for undeclared interfaces.

`kind` defaults to the target's kind, or `interface` without a target. Supported
kinds are `interface`, `connector`, `terminals`, `leads`, `entry`, `pads`, and
`port` (for example a fluidic fitting). A target's access can be described as
`entry`, `leads`, or `interface`; it cannot be relabelled as different physical
hardware. Connector, terminal, pad, and port exposures require a physical target.
These access descriptions do not establish mating compatibility.

## Hardware library authoring

Declare physical contact groups once inside the module that owns the hardware:

```python
endpoint("face", kind = "connector", contacts = {
    "1": "J1:1",
    "2": "J1:2",
    "3": "J1:3",
})
```

Keys are contact designations. Values are **relative component paths and actual
physical pin names**, separated by `:`. `contacts` accepts strings, not pin/net
expressions: a net can belong to several physical contacts. Nested component
paths use `/`, such as `connector/X:face.1`. Forward references are resolved and
validated after evaluation. Every referenced port must belong to the declaring
module. A group cannot repeat the same physical port under two labels.

Contact groups can span several components, such as a terminal strip. They can
include unassigned contacts; exposing IO does not remove the other contacts from
the group. Defining a group does not automatically expose it on an enclosing
assembly. A module can target its own group with `at = "face"`.

## Nesting and grouping

A cabinet may explicitly re-export the IO exposed by a child board:

```python
expose("field", at = "PCB.field")
```

This keeps the board's original endpoint identities and physical port IDs.
If the board exposes `field` through two endpoints, both survive re-export.
An optional `kind = "entry"` describes how that access crosses the cabinet.
Without a cabinet declaration, the board's exposure remains local to the board.

`at` names a local group, a descendant's group, or a descendant's explicitly
exposed IO. A child's exposure takes precedence over a same-named contact group,
preserving its selected contacts and boundary description. References cannot
point outside the declaring module. Local references name physical groups;
re-export references descend the hierarchy, so they cannot form cycles.

One connector can carry several logical IO groups: expose them separately at the
same target. Consumers can group the resolved results by physical endpoint
identity. One logical interface can span several endpoints by exposing subsets:

```python
expose("field", at = "J1.face", pins = {"power": "1", "return": "2"})
expose("field", at = "J2.face", pins = {"signal": "7"})
```

Without `pins`, every selected IO field must match exactly one contact in the
target by its **exact net identity**. Resolution never follows electrical
continuity through contacts, terminals, or wires. Ambiguous matches require
`pins`; the resolver never picks the first contact on a potential.

`pins` maps relative IO field names to contact designations in a physical group.
When targeting re-exported IO, its relative field names are the mapping targets.
An explicit map selects a subset and must agree with existing wiring. It creates
no connection. An IO field or physical port cannot be exposed twice within one
module. An empty map has the same meaning as omitting `pins`.

Selectors can name nested fields (`field.power`) or zero-based array entries
(`channels.0.p`). For scalar IO, the relative field key is `""`, so an ambiguous
scalar can use `pins = {"": "2"}`. Literal dots and percent signs in IO field
names are escaped as `%2E` and `%25`, as in graph names.

Use `at = "PCB:field.power"` to re-export a nested selector. The colon spelling
also disambiguates instance names containing dots. `X10.face` is shorthand for
`X10:face`. An instance path can contain `/`; no drawing coordinates or physical
lengths belong in an exposure.

## Graph contract and validation

Each instance has optional `endpoints` and `exposures` metadata. Old saved graphs
omit them and remain valid. Endpoint groups store absolute physical port IDs;
exposure targets store the owning instance and group/IO name separately.

`Design::external_interfaces(scope)` resolves explicit exposures into endpoint
identities, access kinds, and relative IO field-to-net/port mappings. A missing
physical target has no invented port. Ordinary IO remains in `Instance::io` and
is not returned as an implicit exposure. Multiple results may reference the same
physical endpoint; they are separate IO associations, not duplicate hardware.

`Design::validate()` checks these declarations, including on saved JSON. Invalid
references, scope violations, repeated contacts, overlapping exposures, unknown
fields, incorrect pin mappings, and ambiguous contact selection fail validation.
Metadata changes are included in instance diffs. Electrical nodes, ports, nets,
segments, and component counts remain unchanged.

The stand and configurable stand annotate their cabinet connector, harness
connector and lead ends, and junction-box entry. Tests cover these real examples,
nested PCB/cabinet re-export, split interfaces, shared endpoint identities, spare
contacts, fluidic access, ambiguity, legacy graphs, and malformed saved metadata.

## The viewer read model

The browser cannot call `external_interfaces`, so each build resolves every
module's access into `Design::boundaries` and serializes it with the graph. It is
derived, never authored: `derive_boundaries()` recomputes it on every build and
loading a saved graph ignores whatever the file says, so the resolved answer can
never contradict the declarations it came from. `BOUNDARY_MODEL_VERSION` names
its shape; a viewer that does not know a version reads no boundaries rather than
half of an unknown one.

Each access carries a stable scoped identity, the module whose boundary it is,
the access kind at that boundary, the physical group behind it, what that group
physically is, the components owning the contacts, and every contact of the
group — exposed here or not — with its original port, net, and whether anything
outside its own component is on it. An access with no declared hardware has its
own identity and no invented ports.

Both sides of a comparison are resolved separately and never against each other,
so a removed connector still resolves to its own old ports.

A carrier that lands on an access is recorded from both sides: the equipment's
access names the harness that reaches it, and the harness's own connector or
lead end is named alongside. That is two declarations sharing exact nets, and
nothing more — whether the two housings mate is a separate statement, and the
graph reports its absence as a finding rather than assuming either way.
