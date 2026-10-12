# Review of steps 1 to 6

10 October. A review of the six implementation commits on this branch
(`f47efe0` to `8dc0a6c`) against [kernel.md](kernel.md) and
[plan.md](plan.md). It records what was checked, what was found, and what
each finding asks for. Nothing in the code was changed by the review.

## Verdict

The implementation matches the contract and the plan's steps 1 to 6. The
kernel crate is small and knows nothing about cables, connectors or
drawings. One finding is a question about the model and should be settled
before the layout PR (finding 1). The rest are follow-ups.

## What was checked, and how

| Check | Result |
|---|---|
| `cargo test --locked --workspace`, rerun for the review | 131 pass, conformance included |
| Conformance gate, nine examples and four fixtures | pass |
| Viewer model tests | not rerun; the implementer reports 47 pass, 3 skipped |
| Viewer browser tests | not rerun; the implementer reports 43 pass, 15 skipped |
| CI on these commits | green on the push that carried this page (`e10e721`), the first run on the implementation: formatting, lint, the Rust suite with conformance, the browser tests, both example builds. The workflow change (`fetch-depth: 0`, a cache for the pinned v1 build) works |
| A type name declared twice with different records | errors, and the message names the type |
| A module net with fewer than two ports in stand-1 | none |

A fresh v2 build of stand-1:

| | Count |
|---|---|
| Instances | 75 |
| Ports | 156 |
| Module-owned nets | 78 |
| Component-owned nets | 63 |
| Nodes | 14 (v1: 16; the tank's volume joins three) |
| Boundaries | 120 |
| Mated pairs | 1 |
| Findings | 0 |
| Types | 26 |
| `design.json` | about 117 KB, of which types 12 KB |

Read in full: `pf-ir`, `pf-assemblies`, `pf-eval/src/build.rs` and the
naming and module code, `tests/conformance.rs`, std, the hardware library
diff, `viewer/model.js`'s `PF.read`, and `derive` and `cutlist` in `pf-cli`.

## The implementer's departures from the plan

| Departure | Judgement |
|---|---|
| A net made for an unpassed io field is owned by the parent (`plant/net:CAB-1.x10.loop_p`) | Correct, and a real catch. The contract's examples broke invariants 2 and 3. The junction between a cabinet's connector and a harness's plug is in the plant |
| Steps 3 and 4 are one commit | Fine. Neither is green without the other |
| Names are read from the syntax tree, not from an export hook | Fine. Same rule, and it covers `x = io(T) if cond else None` |
| `net(domain)` is a type and a constructor | Fine |
| A prelude gives every sheet nine std names | Fine, now listed in the contract |
| A fuse terminal joins its points; a tank is one volume | Both from the paper set (designs 02 and 10). The gate excepts them by type, so nothing else hides behind them |
| Assembly and Loom views off, `--overlay` gone, layouts kept as unread files | As planned |

Two consequences of the io-net change worth knowing. Invariant 4's "owned by
the module itself" case now only happens at the root. And a net's id depends
on who created it: the nets a harness and a cabinet share are named after
whichever child declared the io first.

## Findings

### 1. "Is this a conductor" has two answers and no home

The viewer decides wire or place from the `presentation` aspect
(`draw = "connection"`, `kind = "screen"`), in `PF.read` in
`pathfinder/viewer/model.js`. The cut list decides from "has a `length`
attribute and a `part` aspect", in `cutlist` in
`pathfinder/crates/pf-cli/src/lib.rs`. v1 answered this with a link's role.
Roles left the kernel, which is right, but nothing replaced them, and a
drawing hint should not decide what gets cut.

Asks for: one fact that both read, most likely on the type record, decided
before `pf-harness` (step 7) becomes a third reader. Recorded as O10 in
[decisions.md](decisions.md).

### 2. The viewer is adapted, not migrated

`PF.read` rebuilds v1's links, roles and bundles from the v2 records, and
the drawings still run on those. It also passes straight through any design
that already has a `links` array, so many model tests still feed v1-shaped
fixtures. The browser tests do build real v2 designs.

Asks for: acceptable for this PR. Removing the adapter and the pass-through
is now part of step 9.

### 3. Merging removes working features until the follow-up PRs

| Feature in v1 | State after this PR | Comes back with |
|---|---|---|
| Assembly view | off, tests skipped | step 9 |
| Loom view | off, tests skipped | step 9 |
| Mating and contact-fit findings | gone | step 11, manufacturing bucket |
| `connected`, `isolated`, `max-length` requirements | every requirement reports insufficient | step 11, and step 7 for length |
| `--overlay` | gone | not planned; attribute inputs arrive with step 8 |
| Routed lengths in `pf cutlist` and `pf connections` | no route data | step 7 |
| Findings in the validation-review and mated-pair examples | none shown | step 11 |

Each was agreed in principle. The table is here so the loss is accepted in
one place and not discovered.

### 4. The authoring surface was wider than the contract said

`Component` takes `pin_aliases`, which the builtin table did not list. It
only lets a pin whose name is not an identifier be reached under another
attribute name, and nothing of it reaches the design. The table lists it
now. The prelude and `aspect(append = True)` were already written down by
the implementer.

### 5. `pf-harness` and `pf-graph` are orphaned v1

`pf-cli` depends on `pf-ir`, `pf-assemblies` and `pf-eval`. `pf-harness`
still depends on `pf-graph`, and both still build and test in the workspace.
Their tests pass but test v1. Expected until steps 7 and 10.

### 6. Small things

| Where | What | Asks for |
|---|---|---|
| `pf-assemblies/src/mating.rs` | `ContactSpec` still carries `termination`, which was decided not to be a check input | drop the field |
| `pf-ir/src/lib.rs` | `Design::instance` is a linear scan, called inside node derivation and `Finding::new`; quadratic on large designs | index by path once |
| `std/generics.star` | a generic `Connector` has a bare type record with no pin table, and carries its symbol, about 2 KB, on every instance | accept, or generate one type per distinct connector shape |
| `std/Cable.star` | the cable module's attributes repeat the conductor spec each core also carries | pick one place |
| `pf-eval/src/build.rs` | the comment in `component()` says every check runs before the first record is written; the instance is pushed before its fresh pin nets are made, and a clash there leaves it behind | harmless, the build fails either way; fix the comment or the order |
| `pf-ir` | 699 lines of source plus 307 of tests; the plan's target was under 700 with tests | accept; the source is the number that matters |
| `pathfinder/README.md` | later sections still describe v1 | step 10 |
| `examples/assembly-placements` | layout-only config was removed from the sheet | returns with the layout file in step 8 |

## Recommendation

CI is green, so nothing blocks on the build. Settle finding 1 before the layout PR starts, since it
is a question about the model and not cleanup. The first two rows of the
small-things table are a few lines each and fit in this PR. Everything else
is in the plan.
