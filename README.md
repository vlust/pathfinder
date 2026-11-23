# Pathfinder

Code-first, end-to-end engineering. Pathfinder evaluates a system written in
Starlark sheets into one design of instances, ports and nets spanning
electrical and fluidic connections, derives what a workshop needs to build it
(wire lists, cut lists, panel layouts, bills of material), and writes a
self-contained viewer of the build.

The code explains itself: `cargo doc` for the kernel contract (`pf-ir`) and
each crate's job, hover in the editor for everything a sheet can call, and
`pf library` for the types a project can use. Open questions and planned
work are GitHub issues.

Pathfinder is one attempt at end-to-end engineering (ETEE): one typed,
version-controlled source that every discipline edits and everything else is
derived from. `docs/vision.md` describes that idea; this repository is the
tool.

A page that walks through the ideas, one valve at a time:
<https://vlust.github.io/pathfinder/>.

## Status

Exploratory. This repository is where one design for code-first hardware is
being worked out, and it is shared as that: thoughts and ideas, not a product.
It makes no promises. Nothing is stable, nothing is supported, and any sheet,
record or output can change or go without notice. Take from it what is useful.

## Development environment

With Nix and flakes, `nix develop` at the repository root gives the pinned
Rust toolchain and Node.js 22. With direnv, run `direnv allow` once and every
shell, and Zed, enters it on its own.

Without Nix, rustup reads `rust-toolchain.toml` (stable with rustfmt, Clippy
and rust-analyzer) and mise reads `mise.toml` (Node.js 22): run
`mise trust && mise install` once. `pathfinder/run` finds Cargo in `~/.cargo`.

## Build an example

```sh
pathfinder/run build examples/relay-cabinet/plant.star -o out/relay-cabinet
```

Open `out/relay-cabinet/index.html`. `pathfinder/run` is `pf` run from the
workspace: `pf check`, `pf watch --serve`, `pf bom`, `pf cutlist`,
`pf connections` and `pf library`; `pf --help` lists them.

## Test

```sh
cargo test --locked --manifest-path pathfinder/Cargo.toml --workspace -j 2
cargo clippy --locked --manifest-path pathfinder/Cargo.toml --workspace --all-targets -- -D warnings
npm ci --prefix pathfinder/viewer
PF_BROWSER=$(which google-chrome) node --test pathfinder/viewer/model.test.mjs pathfinder/viewer/app.test.mjs
```

The viewer is compiled into `pf`, so rebuild it after editing anything under
`pathfinder/viewer/`. `PF_UPDATE_GOLDEN=1` regenerates the conformance
goldens under `pathfinder/tests/conformance/` after an intended change.

## Layout

| Path | Holds |
| --- | --- |
| `pathfinder/crates/` | the kernel, the evaluator, the assembly crates and the `pf` command |
| `pathfinder/std/` | `@pf`, the Starlark standard library |
| `pathfinder/viewer/` | the offline viewer and its tests |
| `libraries/hardware/` | `@hardware`, the shared parts catalogue |
| `examples/` | example projects; each `plant.star` says what it shows |
| `site/` | the page above; CI builds its demo from `examples/methalox` and publishes it |

## Licence

MIT, see `LICENSE`: do whatever you want with it. The viewer bundles ELK
(`pathfinder/viewer/THIRD_PARTY.md`) and two typefaces
(`pathfinder/viewer/fonts/`) under their own licences.
