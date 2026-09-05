# Pathfinder

Implementation of [the v0 plan](../plan.md). Phases 0 and 1 are implemented:
the Rust workspace, graph IR, builder, node derivation, JSON serialization,
record diff, and a minimal static viewer that lists instances and counts.

Starlark evaluation starts in phase 2. `pf-eval` currently reports an explicit
unsupported-operation error. No `.star` language constructs evaluate yet;
`check`, `netlist`, `bom`, `watch`, and the interactive viewer are still planned.
The dream examples in `../examples/` remain design documents.

## Run

Install stable Rust using rustup, then run from this directory:

```sh
cargo test --workspace
cargo run -p pf-cli -- build --help
cargo run -p pf-cli -- build --demo -o ../out
```

If Rust is installed but Cargo is not on your PATH, first run
`. "$HOME/.cargo/env"`. The demo loads `tests/fixtures/demo.json`, validates and
derives its graph, and writes `../out/design.json` and `../out/index.html`.
Open the generated HTML directly in a browser. It contains both its data and
JavaScript and needs no server, network access, or viewer build step.
`viewer/index.html` is an embedding template, not the generated page.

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
required io, interface typing, and source-file diagnostics belong to the
evaluator in phase 3 and are not implemented by this graph milestone.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The graph integration tests build a cable between two connectors, assert the
full node membership, round-trip JSON, add a core, check domain failures and
cross-assembly continuity, and verify deterministic reconstruction. CLI tests
exercise generated artifacts, HTML escaping, argument parsing, and the explicit
failure for unimplemented Starlark builds.
