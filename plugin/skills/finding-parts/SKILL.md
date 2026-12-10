---
name: finding-parts
description: How a part is chosen for a Pathfinder sheet from the libraries a project loads. Use while picking any bought part for a sheet (a terminal, connector, contact, cable, relay, contactor, breaker, supply, soft starter, safety device or chip) before you write its call, and when reviewing a part choice. Covers the checks a power or safety part needs before it is chosen.
---

# Finding a part

A sheet calls a library's type by its name and never states an mpn
(authoring-pathfinder, rule 4), so choosing a part is choosing a type. This
skill is how to find it, read what it says, and check it fits before the
sheet depends on it. When no library has it, `adding-parts` adds it.

## The loop

```sh
pf library                                  # each library by kind: how many, who makes them
pf library find <words> [--kind K] [--maker M]   # best first, a line a type, families together
pf library show <NAME|mpn>                  # one type whole: load line, family, values, unread, pins, landings
pf library check <@name>                    # what a library leaves unread, per type
```

`find` reads names, mpn, kind, maker, series, family, every part value,
mating face and doc; `24v` finds `24 V`. A type is one line, `file:line
NAME kind maker mpn doc`. The types one library function made (`_af`,
`_ms132`) are one family: a line naming it, then a line a type with the
values that tell them apart; a family too long to list shows its range,
and `find <function>` lists it. Faint matches are counted at the end;
`--all` lists them. `show` gives the `load(...)` line to copy. A library
that keeps datasheets has the part's under `<library>/datasheets/<mpn>/`;
grep its `source.md` for a value the type does not carry.

## The rules

Each rule has its reason and where it came from.

### 0. A circuit a library's module settles is taken whole

Before choosing the parts of a circuit one by one, look for a module that
makes it: `pf library find module <words>` (an incoming supply, a 24 V
supply, a motor or drive feeder, a service socket, an emergency stop).
`pf library show <Name>` gives its load line and every parameter with its
doc. The module picks each part by the values you give it (a motor's
current, a branch's load) and cites the maker's document or the standard
for each rule. Where you choose a part yourself, pass it, `starter =
MS132_4_0`: the module checks it as it checks its own, and stops the build
at your line naming what the part needs.

**Why:** seven cabinet sessions spent 44% of their time choosing parts and
weighing whole circuits that a module settles once.
**From:** the control-cabinet modules, 10 Dec 2026.

### 1. Search before you choose, by what the part must do

Search by kind and rating (`find contactor 24v`, `find --kind supply
24v`), by maker (`--maker abb`), and by mpn when one is in mind. Try the
words the maker uses: a type's doc and designation are the maker's. Prefer a type that is there:
it was read against its datasheet, and other sheets use it.

**Why:** a part already in a library has been read once; choosing another
means reading again, and two types for one part drift apart.
**From:** Diode's `registry-search` skill, before its `librarian`
(github.com/diodeinc/pcb/tree/main/skills), via #35.

### 2. Read the record, not the name

Before a type goes into a sheet, read it with `pf library show`: its
doc, its `datasheet` (with the day it was read and what is unread), its
pins, and its landings: which conductor sizes and forms each terminal
takes. A value in `unread` may still be fine for this use, but know that
it is a gap, and say so where the sheet relies on it.

**Why:** a name says what a part is called; the record says what it was
read to do. The motor station's late changes each came from a value no one
read until a check failed.
**From:** #35.

### 3. Check a power or safety part before it is chosen

For every part that switches, supplies or protects power, and every part
in a safety function, answer these from its record or datasheet before the
sheet uses it:

- **Control supply.** What each device needs to operate: a coil's voltage,
  a soft starter's control supply (the PSTX142 wants 100 to 250 V AC, and
  24 V DC only for its control circuit), a safety relay's supply. Name
  where in the design it comes from. A supply that is not there is a part
  to add: a 400 V system without a neutral has no 230 V without a
  transformer.
- **Coil pull-in against what drives it.** A coil's pull-in power or
  current, not its holding one, against the rating of the output that
  switches it: a safety output (the EL2904's 0.5 A per channel) or a relay
  contact. A contactor too large for its driver needs an interposing relay.
- **Contact rating against the current.** The rating in the utilisation
  category that applies (AC-3 for a motor, AC-1 for a resistive load,
  DC-13 for a DC coil) at the voltage used, against the current the
  contact switches; a thermal current alone is not a switching rating.
- **PE against the phase.** The protective conductor's size against the
  phase conductor's (IEC 60364-5-54: equal up to 16 mm², 16 mm² up to
  35 mm², half above), and a PE terminal that takes that size.
- **Which contact sizes a connector family has.** Before a family is
  chosen for power, find the insert arrangement that has the contact size
  the current needs (the umbilical's D38999 needed size 8), and that the
  library has its contacts and a sealing plug for every cavity size left
  empty.

**Why:** in the motor station each of these was found after the part was
in the sheet: the safety output could not pull in the coil, the 400 V
system had no neutral and so needed a transformer, PE sizes were stated by
hand, and the D38999 needed size 8 contacts. Each forced a change late.
**From:** #35, the motor station case study, Nov 2026.

### 4. A missing part is added, not improvised

When no library has the part, use the `adding-parts` skill with its link or
mpn. Do not write a type in the sheet, and do not choose a similar part
because it is there when it does not fit. A design that needs a part before
the library's change is merged can load the library's working copy through
`pathfinder.local.json` beside its `pathfinder.json` (the reader's own,
never committed); after the library's commit is pushed,
`pf library update <name>` moves the project's pin to it.

**Why:** a type written in a sheet is read by no one against a datasheet,
and a near match moves the gap into the design, where it is found late.
**From:** #52; the library sources in `pf-eval` (`sources.rs`).
