# ETEE / Pathfinder

Code-first, connected engineering. Pathfinder evaluates a system defined in
Starlark into one graph spanning electrical and fluidic connections. Its
self-contained viewer lets you browse assemblies, trace physical connections,
and compare design changes.

## Start here

- [Pathfinder development and language reference](pathfinder/README.md)
- [Editing in Zed and authoring conventions](docs/authoring.md)
- [Integrated stand showcase and diff tour](examples/stand-showcase/README.md)
- [Runnable GN2 stand](examples/stand-1/README.md)
- [Shared hardware catalogue](libraries/hardware/README.md)
- [Harness construction showcase](examples/harnessing/README.md)
- [Cabinet I/O on sourced Beckhoff and WAGO hardware](examples/cabinet-io/README.md)
- [Scoped Validation review example](examples/validation-review/README.md)
- [Relay, solenoid valve and hand valve: continuity in a state](examples/relay-valve/README.md)
- [Open work and roadmap decisions](work/README.md)
- [Connectivity engine design and open questions](docs/pathfinder.md)
- [End-to-end engineering vision](docs/vision.md)

## Development environment

With Nix and flakes enabled, enter the pinned development shell from the
repository root:

```sh
nix develop
```

It provides Rust, Cargo, rustfmt, Clippy, rust-analyzer, and Node.js 22 (with npm)
for the viewer tests. The shell also includes a C compiler through `mkShell`.
Run the existing Cargo commands inside it; no global Rust installation is needed.

With [direnv](https://direnv.net) and nix-direnv installed, the shell loads by
itself: run `direnv allow` once in the repository, and every `cd` into it enters
the shell. Zed reads the same `.envrc` however it is opened, so rust-analyzer,
the Pathfinder tasks and Zed's terminal all use the pinned toolchain.

Update the pinned tools with `nix flake update`.

## Build the example

From the repository root, with stable Rust installed:

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1/plant.star -o out/stand-1
```

Open `out/stand-1/index.html` in a browser. This is the explicit, one-probe
design: edit its named components and pin maps directly.

The separate configurable variant demonstrates adding a probe and comparing
the result with its own baseline:

```sh
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1-configurable/plant.star -o out/stand-1-configurable
cargo run --locked --manifest-path pathfinder/Cargo.toml -p pf-cli -- build examples/stand-1-configurable/plant.star --config n_probes=2 --against out/stand-1-configurable/design.json -o out/stand-1-two
```

Open `out/stand-1-two/index.html` and enable **Hide unchanged**.

## Workspace

| Path | Purpose |
| --- | --- |
| `pathfinder/crates/` | Graph model, Starlark evaluator, harness analysis, and CLI |
| `pathfinder/std/` | Reusable Starlark modules |
| `pathfinder/viewer/` | Offline viewer and browser tests |
| `pathfinder/tests/fixtures/` | Regression inputs, rejection cases, and golden graph |
| `libraries/hardware/` | Shared component definitions and cable catalogue |
| `examples/harnessing/` | Focused pair, shield, splice, and wire examples |
| `examples/cabinet-io/` | Field circuits on sourced Beckhoff terminals and WAGO blocks |
| `examples/stand-showcase/` | Integrated demonstration project and repeatable diff scenarios |
| `examples/stand-1/` | Explicit main design, exercised in CI |
| `examples/stand-1-configurable/` | Probe-count configuration and comparison example |
| `docs/` | Lasting vision, architecture, and authoring references |
| `work/` | Roadmap decisions, temporary plans, and comparison notes |
| `work/archive/` | Completed plans and superseded reviews, pending deletion decisions |

Run the Rust checks with `cargo test --locked --manifest-path pathfinder/Cargo.toml --workspace`.
Viewer test setup and development commands are in the implementation reference.
Generated output goes in `out/`; build caches and installed test dependencies
are ignored by Git. Earlier experiments and drafting notes are available in
Git history.
