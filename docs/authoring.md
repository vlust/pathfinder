# Editing Pathfinder designs

Open the repository root in Zed, with the Starlark extension installed. The
repository's `.zed/settings.json` keeps Starlark highlighting and outline support,
uses four-space automatic indentation, and runs Pathfinder's own language server,
`pf lsp`, in place of the Bazel/Buck/Tilt servers. Those do not understand
Pathfinder's `config`, `Cabinet`, and other builtins, or the `@hardware`, `@pf`,
and `//` import resolver, so their unknown-name and unresolved-import messages
were not Pathfinder diagnostics.

`pf lsp` resolves paths through the evaluator's own resolver, so the editor opens
exactly the file a build loads:

- Go to definition on a loaded name jumps to its definition in the library, and
  on a `load()` or `Module()` path opens that file. All of `@hardware/…`,
  `@pf/…`, `//…` and relative paths work.
- Hover shows the signature and documentation of builtins and the docstring of
  Starlark functions; completion offers what is in scope.
- Warnings cover unknown names, misplaced loads and unused arguments. Pathfinder
  idioms are not flagged: re-exporting loaded names from an interface file,
  `_ok = None if cond else fail(...)` assertions, and `_private` helpers.

A `//` path means the directory of the entry file a build starts from. An editor
has no entry file, so the server tries each directory from the current file
upward, up to the nearest `pathfinder.json`, and opens the first that names an
existing file.

Use **task: spawn** and select **Pathfinder: check stand** or **Pathfinder: check
harness examples** to run the real evaluator and engineering checks. The tasks
save all edited buffers before checking, so changes in imported hardware files
are included. Build tasks write the offline viewer; watch tasks rebuild on saved
changes and print a local preview URL. **task: rerun** repeats the last task.
The shared `pathfinder/run` launcher, used by the tasks and the language server,
loads `~/.cargo/env` when Cargo is missing from Zed's PATH, and otherwise enters
the repository's dev shell through direnv or `nix develop`.

These tasks deliberately check an entry project, rather than evaluate the current
file independently: an assembly can require configuration and IO supplied by its
parent. A valid `cabinet.star` is not necessarily a runnable root design.

Evaluation results still appear in the task terminal, not as inline squiggles:
the language server parses and lints a file, but does not evaluate the design.
There is no pin completion or rename yet.
See [Zed language configuration](https://zed.dev/docs/configuring-languages) and
[project tasks](https://zed.dev/docs/tasks) for the editor mechanisms used here.

## Write the assembly as a reviewable design

For small designs, write one named component or module instantiation per physical
item. Give ordinary circuit nets and interfaces meaningful names. Connect leaf
components through their declared pin parameters. State configurable contact
and core assignments in literal maps, one entry per line when a map is large.
An engineer should be able to search for a contact designation and read the
connection without calculating an index or mentally expanding a comprehension.

```python
temperature = Rtd2Wire("tank_temperature")
probe = Pt100Probe("TT-101",
    p = temperature.p,
    n = temperature.n,
    well = tank.well1)
Cable(name = "W101", ITF = Rtd2Wire,
    A = temperature, B = jb.temperature,
    core_map = {"p": "1", "n": "2"}, length = mm(2500))
```

The shared probe definition declares `"p": Pin("1", Net)` and
`"n": Pin("2", Net)`. Thus `p=` and `probe.p` refer to physical contact `1`.
Typos, duplicate assignments, and wrong connection domains fail evaluation.
Omitted optional pins remain available through named handles for later wiring;
definitions can use `required = True` to demand a connection at construction.
The older physical `pins` dictionaries remain supported. These parameters are
validated by the evaluator; they do not yet provide Zed completion.

Keep circuit names separate from physical markings: `temperature.p` describes
intent; contact `7` and core `1` identify different pieces of hardware. A shared
logical interface does not mean the two pieces use the same numbering. State
connector contacts, terminal positions, and harness cores as separate maps. The
two halves of one mating interface should share the agreed contact map.

Use modules to package a useful assembly with named IO, then instantiate each
occurrence explicitly. Library implementations may iterate over an authored map
to construct terminals, connector contacts, cable cores, or drawing geometry.
The design decisions belong in the map; iteration should not silently choose
their allocations. Configurable product families can still use loops where that
is their purpose. This is an authoring convention, not a new language restriction.

The main [stand](../examples/stand-1/README.md) follows this style. Its original
[configurable variant](../examples/stand-1-configurable/README.md) remains available
to demonstrate probe-count overrides and stable identities as hardware is added.
They are separate examples; apply intended shared hardware changes to both.

Where a module's io is physically reached is not declared. Under
[kernel v2](v2/kernel.md) it is derived: the ports on an io field's net inside
the module, and the ports on it outside. A connector among them is recognised
by its `mating` aspect, and two connectors whose faces sit on the same nets
are a mated pair. Sheets written for kernel v1 lose their `expose(...)` and
`mate(...)` lines and nothing else.

## What to take from Zener

Diode's [Zener specification](https://github.com/diodeinc/pcb/blob/main/docs/pages/spec.mdx)
requires ordinary nets to have a name, either explicitly supplied or inferred from
an assignment, and identifies modules as its primary hierarchical design mechanism.
Its component examples use explicit pin-to-net maps. These support a similar
direction here: named connections, visible allocations, and module composition.
The specification does not establish a blanket ban on loops. Pathfinder
follows Zener's naming rule exactly: a net, interface instance, io or config
assigned to a top-level variable takes that variable's name, an explicit name
wins, and a net with no name from either source is an error. A net made
inside a function or a loop takes an explicit name. `NotConnected()` marks a
pin left open on purpose, and `check()`, `warn()` and `error()` are the
in-source assertions.

## The next editor boundary

`pf lsp` already reuses the evaluator's dialect, builtin definitions and import
resolver, parses unsaved buffers without module inputs, and resolves `load()` and
`Module()` to source. What remains is exposing component pins and module
`io()`/`config()` signatures for completion and hover. Full design evaluation
needs an explicit entrypoint and configuration, so assembly diagnostics must
retain that context and point back to the authored pin allocation.

This belongs alongside the evaluator. Harness engineering findings should remain
a separate analysis result, with their assembly scope and pass/fail/insufficient
status preserved, rather than become generic syntax errors.
