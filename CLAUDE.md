# Pathfinder

## What kind of project this is

Exploratory. The aim is to find a good design for code-first, connected
engineering, and nothing depends on this repository yet: no users, no data
to keep, no API to hold stable.

## How to judge an option

- **The end goal is the argument.** Choose what serves the design best.
- **Size is never a reason against.** A migration, a rewrite of the library,
  regenerated goldens, tests to redo, a large or tedious change: none of these
  counts against an option, and none belongs in its list of downsides. Do not
  pick the cheaper option because it is cheaper, and do not defer work only
  because it is a lot of work.
- Deferring is right when the design is not known yet: when an example, a
  datasheet or real data is missing. Say which one.
- **Minimal kernel, everything else derived.** A concept goes into the
  kernel only when nothing outside it can do the job; a concept with no
  remaining example goes.
- **Build the better authoring API**, not the shortest path to one plus an
  offer of the better one: values over names in strings, errors that point at
  the sheet line.

## How an assembly crate grows

An assembly crate turns one kind of assembly into what a workshop needs
(`pf-cabinet`, `pf-harness`). A sheet's layout sheet, `<sheet>.layout.star`
beside it, describes the layout in values; the crate derives every
millimetre, and a file beside the sheet only pins what someone placed on
purpose. Each crate grows in three stages: **explicit**
(builds exactly what is described, reports what is not), **skill** (layouts
made in conversation, every rule recorded in a skill with its reason),
**solver** (a rule that held across real assemblies becomes a default). A
described layout always wins over a solver's choice.

## How we work

- One commit per feature.
- No new markdown. The code explains itself in doc comments and tests.
- An issue is only for what we decide not to do now but must not forget.
  Keep it a few lines. What the tooling can show, such as a library part's
  unread values or a design's findings, needs no issue.

## Build and test

- Run cargo inside direnv with `-j 2` (the default runs out of memory):
  `cargo test --locked --manifest-path pathfinder/Cargo.toml --workspace -j 2`,
  and clippy with `-D warnings`.
- Browser tests need `PF_BROWSER` set to a Chrome.
- The viewer is TypeScript in `pathfinder/viewer/src/` (Preact, signals,
  UI SDK). Run `npm ci` in `pathfinder/viewer` once; `pf-build`'s build
  script bundles it into `pf`. While working on it, keep `npm run dev`
  running there and set `PF_VIEWER` to that directory for `pf watch`: the
  page reloads on every save, with no cargo build.
- `pf` carries the standard library it was built with and reads `@pf`
  from that copy, never from the checkout. While changing `pathfinder/std`,
  set `PF_STD` to that directory: `pf` reads it from disk, and `pf watch`
  rebuilds on every save, with no cargo build.
- `npm run check` typechecks and lints, `npm run format` formats, and
  `npm test` bundles the viewer and runs the unit suites and the browser
  suites (`tests/*.test.mjs`, side by side, about 2 minutes) against that
  bundle, so only a Rust change needs `pf` rebuilt first. One suite runs
  alone with `node --test tests/<suite>.test.mjs`.
- `viewer/src/design.gen.ts` is generated from the Rust types: after
  changing a serialized type, run
  `PF_UPDATE_TYPES=1 cargo test -p pf-cli types -j 2`.
- `pf new` makes a project and `pf develop` serves its workspace: designs,
  libraries, and the uncommitted changes. `pf mcp` gives an agent the viewer
  the person has open under `pf develop` or `pf watch`
  (see `.mcp.json`): show what you mean there, and read what they picked.
- `PF_UPDATE_GOLDEN=1` regenerates the conformance goldens; only for an
  intended change, and say in the pull request what changed.
