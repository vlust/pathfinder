# The Pathfinder kernel

Pathfinder's job is to find the smallest set of primitives from which any
electrical or fluidic design can be built. Everything above them is library
code (`std/`, shared libraries) or derivation (functions and solvers that
produce primitives from intent). This page is the contract for the kernel: what
the primitives are, the invariants the graph enforces, and the rule that keeps
the kernel from growing.

[Design notes](pathfinder.md) explain why; the
[implementation reference](../pathfinder/README.md) describes the authoring
language. This page wins where they disagree.

## The layer rule

```
L0 kernel (Rust)      IR primitives, evaluation, validation, nodes, overlay merge, diff
L1 std (Starlark)     component types, cables, connectors, aspect schemas, checks
L2 derivation         pinouts, gauges, cable formation; Starlark first, Rust solver plugins later
L3 external solvers   placement and routing (cabinet autolayout, formboard, KiCad) → overlays
L4 consumers          viewer renderers, BOM, cut list, netlists, exports
```

Lower layers never know about higher ones. **A new IR record type needs a
written reason it cannot be an aspect.** Domain vocabulary (assembly kinds,
access kinds, connector families, colour schemes) belongs to libraries; the
kernel stores it and does not enumerate it.

## Primitives

| Primitive | What it is | Identity |
|---|---|---|
| **Instance** | A node of the design tree. A *module* is a composition whose behaviour is derived from its children; a *component* is a leaf whose behaviour is declared by its links. | `parent/local-name` |
| **Port** | One contact of a component, in one domain, sitting on exactly one net. | `instance:pin` |
| **Net** | An ideal junction of ports: any number of ends, zero length, no attributes beyond a name. Nets never cross domains. | `owner/net:name`, `owner/net#n` |
| **Link** | A path *inside* one component between **two of its own ports**, with identity and attributes: a wire core, a tube, a connector contact, a terminal's clamp-to-clamp bar. | `component/link#n` |
| **Interface** | A nominal, typed structure over nets: `Rtd2Wire = interface(p = Net, n = Net)`. A *bundle* is one value of it. | `bundle:instance:name` |
| **Node** | *Derived*: nets joined transitively by links. The flat netlist is a view of nodes; the graph keeps the path. | `node:` + smallest member net |
| **Aspect** | Typed data attached to an instance and owned by a library: part, assembly, layout, mating, presentation, requirements, or a namespaced extension. | instance path + aspect name |
| **Overlay** | Values supplied from outside the source, keyed by stable instance path: a CAD layout, a solver's lengths, as-built data. Merged before derivation, recorded in provenance. | file + instance path |

A net and a link are opposites, and that is the whole model of connectivity:

| | Net | Link |
|---|---|---|
| Ends | any number of ports | exactly two ports of one component |
| Length | none (ideal junction) | real |
| Attributes | a name | gauge, colour, length, material |
| Lives | between components | inside a component |

A wire is a component with two ports and one link; a cable has one link per
conductor; a terminal has two ports and a contact link; a mated connector pair
is two components whose face ports share nets. A conductor is never a net: two
wires in one ferrule or a run through a terminal block would merge, and the
path would be lost.

### Link roles

A link's `role` is closed, because the kernel and every consumer must agree on it:

| Role | Meaning | Routed in a harness | Crimped into a contact | Has a colour |
|---|---|---|---|---|
| `conductor` | material with a cross-section carrying the medium end to end: wire, core, drain wire, tube, hose | yes | yes | yes |
| `screen` | a conductor that encloses others: braid or foil shield | yes | no | no |
| `contact` | a zero-length path through a part: connector contact, terminal bar, splice joint, shield bond | no | no | no |

`kind` is a free description (`core`, `drain`, `terminal`, `shield-bond`) for
reading; nothing branches on it.

### Modules and their boundary

A module's `io` declares its ports: each leaf of an io value is a net that
belongs to the module boundary. Where a boundary port is physically reached is
an **access**: `expose(io, at = <ports>)` binds io leaves to the actual
component ports behind them, with a library-defined `kind` such as
`connector`, `terminals`, `leads` or `entry`. A module that re-exports a
child's access passes the child module as `at` and keeps the access's origin,
the module and name where its contacts were declared. An access is resolved
when the module is evaluated; the graph only checks it. See
[module boundaries](module-boundaries.md).

From outside, a component and a module look the same: an instance with ports.
Whether its inside is drawn (white box) or not (black box) is a viewing choice.

## Invariants the kernel checks

`Design::validate` enforces these on evaluated and on saved designs alike:

1. Instance paths form a tree rooted at a module; components have no children.
2. Every port belongs to a component and sits on one net of its own domain.
3. Every link joins two distinct ports of the component that owns it, in one domain.
4. Every net is owned by a module.
5. Bundles and io bindings reference existing nets and bundles.
6. Every access contact's port lies inside the module, and its net is the io
   field it claims to expose. An io field and a physical port are exposed at
   most once per module.
7. Aspect schemas known to the kernel (below) parse and reference only ports
   and instances that exist; extension aspects are stored unchecked under a
   namespaced key (`library.name`).
8. Provenance keys name an attribute or aspect that exists.

Engineering questions (does this wire fit that contact, is this cable long
enough) are **checks**, not invariants: they produce findings with outcomes
`pass`, `fail`, `insufficient` or `not-applicable`, and a design with open
questions stays explorable.

## Aspects

| Aspect | Owner | Contents |
|---|---|---|
| `part` | BOM | purchased-part metadata, grouping key for the BOM |
| `type` | `@pf/components.star` | component type name, attribute schema, datasheet |
| `presentation` | viewer | display kind, purpose, preferred lens, box-or-connection (`Presentation(...)`, or a type's `purpose=`); symbol references and physical views sit beside it as `symbol` and `representations` |
| `assembly` | assemblies | `{kind, attrs}`: the module is built as one physical unit; `kind` is library vocabulary |
| `layout` | harness | placements, branch points, route sections: the format a layout solver emits |
| `mating` | connectors | which pins are the mating face, gender and pin allocation (set by `mate()`), and the product's stated interface: family/role/key, cavities, correspondence, contacts, terminations. Mated pairs are derived: two opposite-gender faces on the same nets (`Design::mates()`) |
| `requirements` | checks | stated constraints a check engine verifies and a solver may target |

Each aspect is one optional, typed field of an instance, and the kernel knows
their schemas. Any other library keeps its own aspects in `extensions`, under a
namespaced key (`acme.cooling`); the kernel stores those unchecked.

Attributes are the instance's own parameter values: a module's `config()`
values, a component type's attributes, and authored extras
(`Component(attributes = ...)`), in one flat `attributes` map. There is no other
bag of properties.

## Provenance and overlays

Every attribute and aspect value is *authored* unless its provenance says
otherwise:

| Provenance | Meaning |
|---|---|
| `authored` | written in source (the default; not stored) |
| `derived` | computed by a named function or rule, e.g. core colours `derived` by `DIN 47100` |
| `overlay` | supplied by an overlay file, e.g. a layout from a formboard tool |

An overlay is a JSON file naming instance paths relative to the root and the
attributes or aspects it supplies for each. `pf build --overlay FILE` merges it
after evaluation and before derivation, so a solver that later replaces a
hand-written `Layout(...)` produces the same records and no kernel change.

## Requirements are checks

A requirement is a stated constraint with subjects and parameters, authored as
`require(check, at = [...], **params)` and stored in the `requirements`
aspect of the declaring module. A check engine evaluates every requirement it
implements and reports a finding; a requirement no engine implements is
reported `insufficient`, never silently passed. The built-in harness checks
(mating, contact fit, route membership, continuity and length) are requirements
every harness carries implicitly.

## Derived read model

Consumers that cannot run Rust read two derived sections that each build
recomputes (`Design::derive_boundaries`, `Design::derive_read`) and loading a
saved design ignores:

- `boundaries`: every module's access, with the whole contact group, the
  origin it was declared at, and what that group physically is;
- `read`: mated connector pairs (`Design::mates`) and per-instance facts:
  display type, the domains it reaches, whether it is made only of conducting
  material, and how many conductors it owns.

Each carries a version; a viewer that does not know it ignores the section and
falls back to the records. Renderers draw from records and these models: a
pair of connectors is drawn mated because the graph derived the pair, not
because both accesses say `connector`. An access `kind` is still shown, as the
library's own word for it.

## Glossary

| Term | Means | Not to be confused with |
|---|---|---|
| Net | an ideal junction of ports | "net" in ECAD tools, which is Pathfinder's *node* |
| Node | derived connectivity: everything at one potential or in one connected volume | |
| Link | a path inside a component between two of its ports | a net, a route section |
| Conductor | a link with role `conductor` | |
| Circuit | the logical signal name an interface field gives a conductor (`rtd1_p`) | a node |
| Access | where a module's io is physically reached | the io itself |
| Mate | two connectors whose face ports share nets | |
| Route section | a run of bundled harness in a layout; it carries components, never invents conductors | a link |
