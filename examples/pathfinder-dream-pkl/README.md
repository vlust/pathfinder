# Starlark vs Pkl for Pathfinder

Two front-ends for the same dream project. `../pathfinder-dream/` writes the
demo plant in Starlark-shaped syntax; this directory writes the identical plant
in Pkl. Both are intended to resolve to the same
`../pathfinder-dream/generated/resolved.json` and the same generated HAL — the
question is only which source is nicer to author, to type-check, to diff, and to
embed in a Rust compiler.

Neither is a proposal. The point is to have two concrete things to dislike.

## The short version

Pkl is better at *describing a plant*. Starlark is better at *constructing*
one. That split is not a matter of taste, it follows from one property: Pkl has
no side effects and no object identity, so `connect(a, b)` cannot exist.

Everything below is downstream of that.

## 1. Connections: a call vs a row of data

Starlark builds the graph by calling into it:

```python
connect(temperature.rtd, rtd_terminals.pins[0:2])
connect(rtd_terminals.pins[0:2], rtd_cable.end_a)
connect(rtd_cable.end_b, rtd_input.inputs[0])
```

`connect` is a host builtin. It mutates a graph that lives in Rust, receives real
port objects, and can reject an RTD-to-digital-output connection *at the call
site*, with a stack trace pointing at the offending line.

Pkl cannot do this. There is no host callback, no mutation, and the value tree
is the entire output. So connections become rows:

```pkl
nets {
  new { endpoints { catalog.ref("T-101", "rtd");        catalog.ref("X1", "pins[0..1]") } }
  new { endpoints { catalog.ref("X1", "pins[0..1]");    catalog.ref("W101", "end_a[0..1]") } }
  new { endpoints { catalog.ref("W101", "end_b[0..1]"); catalog.ref("A3", "inputs[0]") } }
}
```

This is more honest about what a net actually is — an n-ary equivalence class,
not a sequence of binary calls — and it renders straight to JSON. It is also
worse to write, and it pushes the interesting errors downstream.

## 2. The string problem

Look closely at `catalog.ref("X1", "pins[0..1]")`. Three things are wrong with it
and all three are forced:

- **`"X1"` is unchecked.** Pkl values have no identity, so an endpoint cannot
  point at a component; it can only name one. A typo is valid Pkl.
- **`"pins[0..1]"` is a slice expression smuggled inside a string.** Starlark got
  `rtd_terminals.pins[0:2]` for free from the host language. In Pkl the compiler
  has to parse a little range language back out of a string literal — a language
  inside a string is a smell, and it is the kind of thing that survives into the
  final design because it was convenient once.
- **Nothing relates the two halves.** `("A3", "outputs[3]")` is well-typed even
  though `A3` is an EL3202 with no outputs.

You can claw some of this back — key the components by id and validate the refs
against that mapping — but the check is no longer in the language, it is in the
Rust compiler. Which raises the obvious question: if the compiler has to
re-derive all of it anyway, what is the type system buying?

## 3. What the types actually catch

Quite a lot, as it turns out, just not the interesting part.

```pkl
typealias Mm2 = Float(this > 0.0)

class Coe extends Register {
  index: Int(isBetween(0x1000, 0xffff))
  subindex: Int(isBetween(0, 0xff))
}
```

`gauge = -0.5` fails at evaluation with a source span and the constraint text.
`direction = "inout"` fails against the `"input"|"output"` union. A missing
`address` on a module fails. In Starlark all of this is either a hand-written
`fail()` or a Rust-side check on the resulting struct.

But the checks the vision doc actually asks for are all graph-global:

- connecting an RTD pair to a digital-output interface
- leaving one conductor of a two-wire interface unresolved
- two plant tags resolving to one exclusive input channel
- using an output channel as a measured value

None of those are expressible as a per-value constraint in Pkl. They are
reachability and arity questions over the resolved graph, so they live in the
Rust pass in *both* designs. Pkl's typing narrows what the compiler must
re-validate; it does not remove the compiler.

For fairness: `starlark-rust` does support type annotations (`def f(x: str) ->
int`) and Bazel-style providers, so Starlark is not untyped by necessity. It is
just much weaker at declaration-site constraints, and it has nothing like
`Int(isBetween(0x1000, 0xffff))`.

## 4. Patterns: build vs return

The Starlark pattern reads like what it does:

```python
def battery_switching_circuit(name, battery, output, route):
    relay = Relay24V(refdes = route.allocate_refdes("K"))
    field_cable = Cable(id = route.allocate_cable_id("W"), conductors = 2, gauge = mm2(0.75))
    connect(output, relay.coil)
    connect(relay.contact, field_cable.end_a)
    connect(field_cable.end_b, battery.switching)
    return subsystem(name = name, components = [relay, field_cable])
```

The Pkl equivalent has to return a *fragment* — components and nets in one value
— and the caller splices both halves into two different collections by hand:

```pkl
components {
  for (c in batterySwitch.components) { [c.id] = c }
}
nets {
  for (n in batterySwitch.nets) { n }
}
```

Forget one of those loops and you get a plant with a relay in it that is
connected to nothing, or nets referring to components that do not exist. In
Starlark that failure mode does not exist, because the pattern already put the
edges in the graph.

Two more consequences worth pulling out:

**`route.allocate_refdes("K")` cannot be ported.** A stateful allocator needs
mutation. The Pkl version derives `"K-BAT-1"` from the battery instead. I think
this is *better* — allocation order is an invisible input, and a counter means
inserting one component renumbers everything after it and blows up the diff of
every generated drawing. But you lose conventional K1/K2/K3 numbering unless a
later renumbering pass reintroduces it, and that pass is exactly the kind of
thing that then has to stay stable across edits.

**Cycles bite.** The natural way to write the plant is `battery =
components["BAT-1"]`, but `components` already depends on the fragment that
depends on the battery, so Pkl rejects the cycle. Any component a pattern
consumes has to exist as a `local` binding first and then appear in the mapping.
That is a small thing, and it will happen every single time someone writes a
pattern.

## 5. Where Pkl clearly wins: `amends`

This is the one that would make me take Pkl seriously.

```pkl
amends "plant.pkl"
name = "DemoPlant/004"

components {
  ["W101"] { gauge = 0.75; length = 14.5 }
  ["T-102"] = new catalog.Pt100Probe { tag = "T-102" }
}
nets {
  new { endpoints { catalog.ref("T-102", "rtd"); catalog.ref("A3", "inputs[1]") } }
}
```

That is an as-built overlay for one unit: not a re-parameterised copy, not a
fork, just the deltas reality imposed, keyed by id, with everything else
inherited. It maps directly onto three things the vision doc wants and has no
mechanism for yet — per-serial-number as-built data, plant variants, and the slow
feedback path where a tech's connector swap becomes a tracked change rather than
an off-the-books edit. The diff of that file *is* the work order.

Starlark's answer is "call the function with different arguments", which handles
variants and does not handle as-built at all. You would end up building an
overlay mechanism by hand — and it would be worse than Pkl's, which has
well-defined semantics for amending a mapping entry, a listing element, and a
nested object.

Two caveats, both real:

- `amends` only reaches **declared properties**. Anything bound with `local` for
  readability is invisible to the overlay. That is why `plant.pkl` keys
  components in a `Mapping` instead of using the local bindings the Starlark
  version enjoys — the ergonomic loss is the price of overridability.
- The overlay amends the *value in the mapping*. `batterySwitch` was computed
  from the `local battery`, so amending `components["BAT-1"]` would not change
  the derived `K-BAT-1` refdes. Derived values freeze where they were derived;
  overlays applied later do not flow back into them. That is a sharp edge, and it
  is invisible in both files.

## 6. The host language, which is probably decisive

The vision doc picks Rust as the evaluating language on purpose: control
software on the edge, visualisation in the browser, one connectivity kernel
underneath both.

- **Starlark** has `starlark-rust` — a mature pure-Rust implementation, the one
  Buck2 runs on. It evaluates **in process**. You can register native types, so a
  `Net` is a real Rust value in a real arena with real identity, and `connect()`
  is a Rust function. Errors surface with Starlark source spans. This is not a
  minor convenience: it is the whole reason `connect(a, b)` can check the
  interfaces at the call site instead of a pass later.
- **Pkl** evaluates on the JVM, shipped as a GraalVM native binary. Rust talks to
  it as a **subprocess** over a message-passing protocol (`rpkl`, community). You
  get a value tree back and nothing else. There are no host functions: external
  readers let Pkl *read* from a custom URI scheme, which you could abuse as an
  allocator, but doing so makes evaluation impure and breaks the caching and
  determinism that were the reason to pick Pkl in the first place.

So with Pkl the entire connectivity kernel lives after evaluation, on a decoded
JSON-shaped tree. With Starlark it can live *during* evaluation. For a
whole-vehicle harness and an interactive viewer that wants incremental
re-evaluation, in-process matters.

Pkl does win on packaging: real package URIs with checksums and a `PklProject`
dependency file, which is a ready-made answer to "company component libraries".
Starlark has no package manager of its own — Bazel's is Bazel's — so you would
invent one.

## 7. Who is writing this file

The plant file is the one a non-programmer engineer touches. Pkl reads like typed
YAML with functions, and the catalog file reads like a schema. Both are
approachable to someone who has never written a program, and the LSP gives real
completion over the component catalog. Starlark reads like Python, which is
approachable to a different and probably smaller group of people.

The pattern file is the opposite. `battery_switching_circuit` is a program, and
Starlark lets you write it as one.

## Scorecard

| | Starlark | Pkl |
|---|---|---|
| Authoring a plant | ok | **good** |
| Authoring a pattern | **good** | awkward (fragments, no allocation, cycles) |
| Connection ergonomics | **good** (`connect`, real slices) | poor (path strings) |
| Declaration-site types | weak | **strong** |
| Graph-global validation | host pass | host pass |
| Variants / as-built overlays | none | **`amends`** |
| Rust embedding | **in-process, native types** | subprocess, no host functions |
| Package / library story | none | **built in** |
| Rendering the IR | host writes it | **falls out of `output`** |
| Determinism | mutable within a module | **pure** |

## What I take from this

Neither is the answer on its own, and the exercise mostly sharpened what the real
language needs.

1. **`connect()` with real port objects is not negotiable.** Losing it costs the
   call-site error, the slice syntax, and the guarantee that a pattern's edges
   reach the graph. Everything ugly in the Pkl version traces back to that one
   loss. A candidate that cannot express it is out.
2. **`amends` is the best idea in either directory**, and Starlark has no
   equivalent. Overlay-by-id, with defined semantics for mappings, listings, and
   nested objects, is the missing mechanism for as-built and variants. It belongs
   in the design regardless of which syntax wins.
3. **Declaration-site constraints are worth having** even though they cannot
   catch the graph-global errors, because they move a whole class of attribute
   mistakes out of the compiler and into the editor.
4. **Derived-value freezing** (point 5, second caveat) is a genuine trap in any
   overlay system, not only Pkl's. It needs an explicit answer: either patterns
   re-evaluate under the overlay, or overlays are restricted to leaves.

There is an obvious third option this comparison suggests: **Pkl for the plant,
Rust for the patterns.** Data-shaped files stay declarative, typed, and
overlayable; generative code leaves the config language entirely and becomes a
normal Rust library. That kills the pattern-authoring problem and the allocator
problem in one move, at the cost of making patterns unavailable to the people
editing the plant. Whether that cost is acceptable depends on whether patterns
are library work or plant work — and I do not think that question is settled.

## Files

- `catalog.pkl` — part types and interfaces, as classes with constrained types.
- `patterns.pkl` — the battery switching circuit as a fragment-returning function.
- `plant.pkl` — the demo plant; components keyed by id, nets as data.
- `plant-serial004.pkl` — as-built overlay for one unit via `amends`.

The generated artifacts are deliberately not duplicated: both front-ends are
meant to produce `../pathfinder-dream/generated/`, which is itself the claim
being made — the IR and the HAL do not care which surface syntax produced them.
