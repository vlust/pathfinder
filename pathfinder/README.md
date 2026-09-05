# Pathfinder

Implementation of [the v0 plan](../plan.md). Phases 0–2 are implemented:
the Rust workspace, graph IR, builder, node derivation, JSON serialization,
record diff, single-file Starlark evaluator, and a static viewer with component
boxes and ports colored by domain.

Module loading, `io`, `config`, interfaces, and assemblies start in phase 3.
`check`, `netlist`, `bom`, `watch`, and the interactive assembly viewer are
still planned. The dream examples in `../examples/` remain design documents.

## Run

Install stable Rust using rustup, then run from this directory:

```sh
cargo test --workspace
cargo run -p pf-cli -- build --help
cargo run -p pf-cli -- build --demo -o ../out
cargo run -p pf-cli -- build tests/fixtures/parts/SolenoidValve.star -o ../out/valve
cargo run -p pf-cli -- build tests/fixtures/parts/Wire.star -o ../out/wire
```

If Rust is installed but Cargo is not on your PATH, first run
`. "$HOME/.cargo/env"`. The demo loads `tests/fixtures/demo.json`, validates and
derives its graph, and writes `../out/design.json` and `../out/index.html`.
Open the generated HTML directly in a browser. It contains both its data and
JavaScript and needs no server, network access, or viewer build step.
`viewer/index.html` is an embedding template, not the generated page.

The valve fixture shows one component with two electrical pins and two fluid
ports. All four remain separate nodes: a normally closed valve does not
declare unconditional continuity. The wire fixture demonstrates two cable
cores between connectors, using component port handles.

## Implemented Starlark subset

The evaluator uses [starlark-rust](https://docs.rs/starlark/0.14.2/starlark/)
with the standard dialect and these additional globals:

| Declaration | Meaning |
|---|---|
| `Net(name=None)` | Create an electrical net |
| `Line(name=None)` | Create a fluidic net |
| `Component(name, *, pins=None, part=None, segments=None, properties=None, tag=None)` | Declare a leaf component and return its port handles |
| `Part(**fields)` | Capture arbitrary JSON part metadata |
| `segment(a, b, *, kind="wire", **attrs)` | Declare unconditional continuity between two nets in the same domain |
| `mm(value)`, `mm2(value)`, `bar(value)`, `DN(value)` | Create an immutable value with `value` and `unit` fields |

`pins` accepts either a dictionary of net handles or a list of electrical pin
names. A dictionary entry with `None` also declares an unbound electrical pin.
Use `Line()` for fluidic pins. Declared unbound pins receive a fresh net when
the component is created, including pins that are never accessed; every IR
port must reference a net. Their net names derive from component and pin
names, with dots and percent signs escaped to keep the IDs unambiguous.

```python
source = Component("X1", pins=["positive", "return"])
sink = Component("X2", pins={"1": None, "2": None})
Component(
    "W1",
    pins={"a": source.positive, "b": sink["1"]},
    segments=[segment(source.positive, sink["1"], gauge=mm2(0.5))],
    part=Part(kind="wire"),
)
```

`component.pin` and `component["pin"]` return the same net. Indexing supports
numeric-looking or dotted pin names; unknown pins are errors. Nets cannot be
forged by passing strings. A segment in `Component(..., segments=[...])`
belongs to that component; a standalone segment belongs to the root module.
Each segment declaration may be attached to only one component, once.

Quantities serialize as `{"value": 2500, "unit": "mm"}`. They support equality
and field access, without dimensional arithmetic or conversion. Part fields,
properties, and segment attributes capture JSON data at declaration time,
including nested quantities. Metadata dictionary keys must be strings and
numbers must be finite. Cycles or nesting beyond 64 levels are rejected.

Functions, comprehensions, lists, dictionaries, and standard Starlark builtins
work within one file. `load()` explicitly reports that phase 3 is pending;
`Module`, `io`, `config`, `interface`, assembly declarations, behaviours, and
fittings are not registered yet. Evaluation errors include their source
file and span. A failed evaluation leaves previous build artifacts intact.

`pf_eval::evaluate(path)` reads a file; `evaluate_source(filename, source)`
supports in-memory callers. Both create a fresh evaluator and return a
canonical `Design` or an `EvalError` carrying a graph `Diagnostic`. The root
instance name comes from the file stem. The IR records the source basename
so absolute and relative invocations of a single file produce the same graph.

## Graph API

```rust
use pf_graph::{Attributes, Builder, Domain, InstanceKind};

let mut b = Builder::new("plant", "plant.star")?;
let a = b.net(Domain::Electrical, Some("supply"))?;
let z = b.net(Domain::Electrical, Some("load"))?;
b.begin_instance("W1", "Wire.star", InstanceKind::Component)?;
b.port("a", &a)?;
b.port("b", &z)?;
b.segment(&a, &z, "wire", Attributes::new())?;
b.end_instance()?;
let graph = b.finish()?;
# Ok::<(), pf_graph::GraphError>(())
```

`current_instance_mut()` exposes metadata for assembly, io, config, part, tag,
properties, and future declarations. `bundle()` creates interface views over
net/bundle references, including arrays and nested fields. `finish()` checks
references and domains, derives nodes using union-find, rebuilds net port
lists and edge markers, and orders records deterministically. It rejects open
child scopes. The root stays open until `finish()`.

`Design::validate()` checks authored records; it does not trust or check cached
derived records. After reading external JSON, call `Design::derive_nodes()` to
validate and reconstruct those records. `diff(&before, &after)` compares two
canonical designs, producing added, removed, and changed IDs separately for
instances, ports, nets, bundles, segments, nodes, and faces. Diagnostics are
not graph objects and do not participate in this diff.

IDs are opaque to consumers:

| Record | ID rule |
|---|---|
| Instance | `parent/local-name` |
| Port | `instance:pin-name` |
| Named net | `owner/net:name` |
| Anonymous net | `owner/net#ordinal` |
| Bundle | `bundle:instance:name` |
| Segment | `owner/seg#ordinal` |
| Node | `node:` followed by the lexicographically smallest member net ID |

Net owners are always modules, even when created inside a component. Anonymous
net counters are local to each owner module; segment counters are local to
each owner instance. Named nets do not consume anonymous ordinals. Local names
cannot contain `/`, `:`, `#`, or control characters. Bundle separators use `:`
so dots in instance or interface-field names cannot cause ID collisions.

Adding an unrelated node does not renumber existing nodes. Merging or splitting
a node can change its representative ID, and inserting an anonymous net or
segment before existing anonymous records shifts their later ordinals. Prefer
named nets and named child instances where variable-driven additions need
stable identity. Nodes include isolated nets, and continuity never follows
from a component's mere possession of multiple ports.

Connector faces are represented and their references checked. Gender pairing,
required io, and interface typing belong to the evaluator in phase 3.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The graph integration tests build a cable between two connectors, assert the
full node membership, round-trip JSON, add a core, check domain failures and
cross-assembly continuity, and verify deterministic reconstruction. CLI tests
exercise generated artifacts, HTML escaping, argument parsing, source errors,
and preservation of previous output after evaluation fails. Evaluator tests
cover the valve and cable fixtures, quantities, metadata, port handles,
stable implicit net IDs, and invalid declarations with source locations.
