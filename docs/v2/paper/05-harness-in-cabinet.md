# 05 · A breakout harness inside a cabinet

**Stresses:** an assembly inside an assembly; two layout tools over one tree;
where the BOM puts the harness; cross-assembly checks that are really just
schematic checks.

## Hardware

A control cabinet with a bulkhead connector X10 on its wall. Behind X10 there
is no loose wiring to the strip: a prefabricated breakout harness H1 plugs
into X10's inside face and ends in eight ferruled leads landed on strip X1.
H1 is bought, or built on a formboard, as one unit. The cabinet is built as
another.

## Authoring

```python
# cabinet.star
x10 = io("x10", Field)
back = Field("back")
X10 = BulkheadConnector("X10", ITF = Field, face = x10, back = back, gender = "female")
H1 = BreakoutHarness("H1", ITF = Field, plug = back, leads = strip_in)     # a module with Harness() inside
X1 = Strip("X1", ITF = Field, a = strip_in, b = card)
…
Cabinet("CAB-1")

# breakout.star (the harness, its own file)
ITF = config("ITF", Interface)
plug = io("plug", ITF)
leads = io("leads", ITF)
A = ITF("A"); B = ITF("B")
X = Connector("X", ITF = ITF, face = plug, back = A, gender = "male")
W = Cable("W", ITF = ITF, A = A, B = B, length = mm(400))
E = LeadEnds("E", ITF = ITF, a = B, b = leads)
Harness("H1")
```

## Records

```
plant/CAB-1                 module   aspects.assembly = {kind: cabinet}
plant/CAB-1/X10             component, mating face inside and outside? → see below
plant/CAB-1/H1              module   aspects.assembly = {kind: harness}, part = {kind: harness-assembly}
plant/CAB-1/H1/X            component, mating face.*
plant/CAB-1/H1/W            module, 8 cores
plant/CAB-1/H1/E            module, 8 ferrules
plant/CAB-1/X1              module, 8 terminals
```

A bulkhead connector has two mating faces: the outside one (`face.*`) that
the field harness plugs into and the inside one (`back.*`) that H1 plugs
into. In v1 `back.*` was wired, not mated. Here the type says so in its
mating aspect:

```jsonc
"mating": {"faces": [{"ports": ["face.1", …], "gender": "female"}, {"ports": ["back.1", …], "gender": "female"}]}
```

A connector with two faces is nothing special to the kernel: the net
`face.n`-`back.n` is the same, and the mates derivation finds two pairs on
it, one per face.

## Derived

- **Nodes**: one per circuit, through X10's net, H1/X's net, H1/W's core
  net, H1/E's ferrule net, X1's terminal net. Same shape as stand-1's
  field path, folded inside the cabinet.
- **Mates**: `X10.back` with `H1/X.face` (female, male, eight shared nets);
  `X10.face` with whatever is plugged in from outside.
- **Boundary** of CAB-1, field `x10.*`: inside `X10:face.n`. H1 is not on
  the boundary; it is internal wiring that happens to be an assembly.
- **BOM**: the cabinet's list has one line "H1, harness assembly", with its
  own BOM one level down (eight cores, one plug, eight ferrules). Whether the
  cabinet BOM explodes it or buys it is a policy of the BOM consumer, as v1's
  work notes already said (R11).
- **Cabinet layout** (design 12's tool): places X10 at a wall cut-out, places
  X1 on a rail, and routes H1 as one bundle from X10 to X1 with no knowledge
  of its inside. It treats H1 as a placed object whose boundary ports are its
  plug and its eight leads.
- **Harness layout** (design 04's tool): draws H1's formboard on its own,
  because H1's assembly aspect says it is a harness. It does not know it is
  in a cabinet, and does not need to.
- **Wire fit**: core H1/W/3 is 0.5 mm², ferrule H1/E/3 accepts 0.5, terminal
  X1/3 accepts 0.25 to 4. Both checks read the components that share a net
  with each other, and both are schematic checks that never open a layout
  file.

## Verdict

Nothing new. The one rule that makes it work was already stated in v1's
design notes and holds: assembly membership follows the instantiation tree,
and a layout tool stops at a child assembly, treating it as one placed object
with boundary ports. The "cross-domain validation" worry turned out to be
checks over components that share nets, which the kernel already relates.
