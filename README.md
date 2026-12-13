# Pathfinder

Code-first, end-to-end engineering. Pathfinder evaluates a system written in
Starlark sheets into one design of instances, ports and nets spanning
electrical and fluidic connections, derives what a workshop needs to build it
(wire lists, cut lists, panel layouts, board schematics, bills of material),
and writes a self-contained viewer of the build.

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
Rust toolchain, Node.js 22, and the tools a library's datasheets are kept
with: Python, uv, poppler and git-lfs. With direnv, run `direnv allow` once and every
shell, and Zed, enters it on its own.

Without Nix, rustup reads `rust-toolchain.toml` (stable with rustfmt, Clippy
and rust-analyzer) and mise reads `mise.toml` (Node.js 22): run
`mise trust && mise install` once. `pathfinder/run` finds Cargo in `~/.cargo`.

## Skills for Claude Code

`plugin/` is a Claude Code plugin with this project's skills: writing a
sheet, laying out a board, finding a part in a library and adding one from
its datasheet. A session in this repository has them already, through
`.claude/skills/`; install the plugin once to have them in any project,
`pf-library` among them:

```sh
claude plugin marketplace add vlust/pathfinder
claude plugin install pathfinder@pathfinder
```

## Start a project

```sh
pathfinder/run new ~/purge-bench
```

`pf new` creates and commits a project with one design and a library of
its parts, then opens the workspace. Click the design name to browse the
project or **+** to create a design. Each sheet rebuilds as you save it.

Select a part and switch between **Electrical**, **Fluidic** and **Network**
to see its connections on the schematic and in the inspector. For example,
switching a valve from Electrical to Fluidic replaces the coil pins with
the process ports. The physical layout and reports still show the full assembly.

Use the `</>` button to open the source for the current drawing. Press it
again to return. Entering a module without its own layout opens its schematic.
Choose **Layout** to locate its parts in the parent assembly when available.

With T3 Code, each design has its own conversation in **Chat**. The first
message registers the project folder with T3 Code if needed. Select a part
or source line and press `C` to write a comment. Send it or save it for later.

The drawing highlights changes as the design rebuilds. Click the changed
file count to see the source diff. In **Chat**, you can choose a comparison
commit or use **Approve & commit** to ask the session to commit the reviewed
changes locally.

Run `pf develop` to open an existing project or `pathfinder/run develop`
to open this repository's examples.

## Build an example

```sh
pathfinder/run build examples/relay-cabinet/plant.star -o out/relay-cabinet
```

Open `out/relay-cabinet/index.html`. `pathfinder/run` is `pf` run from the
workspace: `pf check`, `pf watch --serve`, `pf bom`, `pf cutlist`,
`pf connections` and `pf library`; `pf --help` lists them.

## Test

```sh
npm ci --ignore-scripts --prefix pathfinder/viewer
cargo test --locked --manifest-path pathfinder/Cargo.toml --workspace -j 2
cargo clippy --locked --manifest-path pathfinder/Cargo.toml --workspace --all-targets -- -D warnings
npm run --prefix pathfinder/viewer check
npm test --prefix pathfinder/viewer
```

The viewer is TypeScript under `pathfinder/viewer/src/`, bundled by
`pathfinder/viewer/build.mjs` when cargo builds `pf-build`; its packages are
installed first. While working on it, `npm run dev` in `pathfinder/viewer`
rebundles it into `dist/` on every save, and with `PF_VIEWER` set to that
directory `pf build` and `pf watch` assemble pages from `dist/` instead of
the viewer built into `pf`: a page `pf watch` serves reloads itself, and no
cargo build is needed. `PF_UPDATE_GOLDEN=1` regenerates the conformance
goldens under `pathfinder/tests/conformance/` after an intended change.

## Layout

| Path | Holds |
| --- | --- |
| `pathfinder/crates/` | the kernel, the evaluator, the assembly crates and the `pf` command |
| `pathfinder/std/` | `@pf`, the Starlark standard library, built into `pf` (`PF_STD` reads it from disk instead) |
| `pathfinder/viewer/` | the offline viewer and its tests |
| `libraries/hardware/` | `@hardware`, the shared parts catalogue |
| `plugin/` | the Claude Code plugin: the skills and the tools beside them |
| `examples/` | example projects; each `plant.star` says what it shows |
| `site/` | the page above; CI builds its demo from `examples/methalox` and publishes it |

## Credits

Pathfinder was created by [Viktor Lust](https://github.com/vlust).
The [engineering vision](docs/vision.md) explains why one design should
connect the work of engineers, software developers and the workshop.

Circuit boards are built on the work of [Diode](https://diode.computer).
Pathfinder writes a board's sheet as a package in
[Zener](https://docs.pcb.new), Diode's Starlark language for schematics; their
[`pcb`](https://github.com/diodeinc/pcb) lays it out in KiCad; and `pf` reads
the board back with `pcb-sexpr`, the reader of KiCad's files that `pcb` uses,
and tessellates its STEP models with their fork of
[Foxtrot](https://github.com/diodeinc/foxtrot), Formlabs' STEP viewer.
Pathfinder runs neither `pcb` nor KiCad: the two tools meet in files.

## Licence

MIT, see `LICENSE`: do whatever you want with it. The viewer bundles Preact
and UI SDK (`pathfinder/viewer/THIRD_PARTY.md`) and two typefaces
(`pathfinder/viewer/fonts/`) under their own licences. Most symbols and
footprints under `pathfinder/std/symbols/`, `libraries/hardware/symbols/` and
`libraries/hardware/footprints/` come from KiCad's libraries, under the KiCad
Libraries License; the `LICENSE` in each says which.
