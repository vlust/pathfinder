# ETEE / Pathfinder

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

## Where things are

- [docs/v2/kernel.md](docs/v2/kernel.md): the kernel contract.
- [docs/v2/decisions.md](docs/v2/decisions.md): every decision and the reason,
  dated, with the open list at the end. Record new decisions there.
- [docs/v2/plan.md](docs/v2/plan.md) and [docs/v2/paper/](docs/v2/paper/): the
  plan and the paper designs that test the kernel.
- [pathfinder/README.md](pathfinder/README.md): building, testing, the
  language reference.
