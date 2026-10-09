# Module boundary interfaces

Status: declarations, graph foundation, and the viewer's boundary read model are
implemented. Assembly draws each module's access points and physical harness
bundles; the inspector reads their contacts. Detailed authored layouts and scoped
BOM and Validation are also available. Remaining viewer work is tracked in the
[decision inventory](../work/README.md).

`io(...)` declares a module's ports: every leaf of an io value is a net on the
module boundary. Where those ports are physically reached is an **access**,
declared with one builtin, `expose(...)`, which names the actual contacts behind
the io. It works on any module (cabinets, harnesses, boards) and creates no
hardware, nets, or continuity. See the [kernel contract](kernel.md#modules-and-their-boundary).

## Declaring access

`expose(io, at = ..., kind = ..., pins = ..., name = ...)`:

- `io` is the io handle returned by `io(...)`, or its name. A field path such as
  `"field.power"` or `"channels.0.p"` exposes part of an io.
- `at` is what the io is reached through. It is a value, never a string:

  | `at` | Contacts |
  | --- | --- |
  | a port group, `X.face` | the pins named `face.*`, labelled by what follows the prefix |
  | a component, `J1` | all of its pins, labelled by pin name |
  | a port, `J1["1"]`, or a list of ports | those ports, labelled by pin name |
  | a dict, `{"1": T1.a, "2": T2.a}` | those ports under those labels; use this when contacts span components |
  | a child module, `X10` | re-export the child's own access that carries this io |
  | omitted | no hardware is named: the io is reachable, nothing says how |

- `kind` is library vocabulary for how the access is reached from outside:
  `connector`, `terminals`, `leads`, `entry`, `pads`, `port`, or anything else a
  library uses. Nothing in the kernel branches on it. It defaults to the child's
  kind for a re-export and to `interface` otherwise.
- `pins` maps io fields to contact labels and may expose a subset.
- `name` names an access declared on physical contacts; it defaults to the io
  name, with dots replaced by `-`. Two accesses with the same name on one module
  are the same physical group carrying different io.

```python
face = io("face", ITF)
connector = Component("X", pins = {"face." + assigned[f]: face[f] for f in ITF.fields} | ...)
expose(face, kind = "connector", at = connector.face)
```

Every io field must land on exactly one contact, matched by **exact net
identity**. Resolution never follows electrical continuity through contacts,
terminals, or wires; an ambiguous match needs `pins`, and the resolver never
picks the first contact on a potential. For a scalar io the field key is `""`,
so `pins = {"": "2"}` chooses between two contacts on one net. Contacts of the
group that carry no exposed field stay in the access unexposed, so a spare
terminal is still drawn as a spare.

## Connectors, strips and lead ends

The generic connector (`load("@pf/generics.star", "Connector")`) is one
component; an assembly exposes its face directly, and the access keeps the
connector's identity (`X10.face`) as its origin:

```python
X10 = Connector(name = "X10", ITF = ITF, face = x10, back = back, gender = "female")
expose(x10, at = X10.face, kind = "connector")
```

Hardware made of several components is a module that declares its own access.
The shared terminal strip exposes `a` and `b` at every terminal, spares
included. Lead ends expose `b` at the ferrules' lead contacts. An assembly
passes them on by naming the child module:

| External access | Declaration |
| --- | --- |
| Cabinet or PCB connector | `expose("field", at = X10.face, kind = "connector")` |
| Externally accessible terminals | `expose("field", at = X2)` |
| Cabinet wire entry, terminating on internal terminals | `expose("field", at = X2, kind = "entry")` |
| Harness leads with ferrules | `expose("field", at = E1)` |
| Open leads without recorded terminations | `expose("field", kind = "leads")` |
| Entry without recorded terminations | `expose("field", kind = "entry")` |
| Explicit generic access | `expose("field")` |

`X2` is the value the child's `Module(...)` call returned
(`X2 = Strip(name = "X2", ...)`). The child is named rather than one of
its io handles because the handle is usually the very bundle the parent passed
in, which cannot say which child it reached.

A re-export copies the child's accesses that carry any of this io's nets and
keeps their **origin**: the module and name where the contacts were first
declared. However many boundaries a connector is reached through, it stays one
connector. If a board reaches `field` through two connectors, both survive
re-export. A re-export can say how the access crosses this boundary
(`kind = "entry"`) without changing what the hardware is: the read model keeps
the declaring module's kind as the access's `termination`.

IO without `expose` remains valid and is still traced in Connectivity. Assembly
uses declared access to draw physical boundaries without inventing hardware for
undeclared interfaces. A child's access is never promoted to its parent unless
the parent exposes it.

## Graph contract and validation

Each module instance carries an `access` list. An access records the io, its
kind, its optional origin `{instance, name}`, and every contact of the group as
`{label, field?, port?}` (a generic access stores `{label, field, net}` and no
port). Accesses are resolved when the module is evaluated; the saved graph holds
the answer, and `Design::validate()` re-checks it (kernel invariant 6):

- access belongs to modules, its kind is not blank;
- every port lies inside the module, and the net under each exposed contact is
  the io field it claims;
- a re-export's origin names an access its descendant really declared;
- an io field and a physical port are exposed at most once per module.

Access changes are included in instance diffs. Electrical nodes, ports, nets,
links, and component counts are unchanged by any access declaration.

## The viewer read model

The browser does not re-check access against the graph, so each build derives
every module's access into `Design::boundaries` and serializes it with the
graph. It is derived, never authored: `derive_boundaries()` recomputes it on
every build and loading a saved graph ignores whatever the file says.
`BOUNDARY_MODEL_VERSION` names its shape; a viewer that does not know a version
reads no boundaries rather than half of an unknown one.

Each boundary carries a stable scoped identity, the module whose boundary it is,
the access kind at that boundary, the physical group behind it (`endpoint`, the
access origin), what that group physically is (`termination`), the components
owning the contacts, and every contact of the group — exposed here or not — with
its original port, net, and whether anything outside its own component is on it.
An access with no declared hardware has its own identity and no invented ports.

Both sides of a comparison are derived separately and never against each other,
so a removed connector still resolves to its own old ports.

A carrier that lands on an access is recorded from both sides: the equipment's
access names the harness that reaches it, and the harness's own connector or
lead end is named alongside. That is two declarations sharing exact nets, and
nothing more — whether the two housings mate is a separate statement, and the
graph reports its absence as a finding rather than assuming either way.
