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
pf library build                  # every library evaluated into out/library.sqlite; prints its tables
sqlite3 -header out/library.sqlite "SELECT ..."   # ask for the parts that fit
pf library show <NAME|mpn>        # read the one or two candidates whole
```

Build the database once a session, and again after a library changes.
It holds what the checks read: values a helper computed, each family's
members, the landing a terminal shares with others. Ask it for what the
part must do, by kind (`SELECT kind, count(*) FROM types GROUP BY kind`
lists them), maker, values (`json_extract(part, '$.width.value')`,
lengths in mm, sizes in mm2, other quantities in V, A, W), the sizes a pin
takes (`sizes`), the face it mates with (`faces`). A rating a library wrote
as text, `"9 A"`, is text: `CAST(... AS REAL)` reads its number, `LIKE` its
words. Then `show` the one or two rows that answer, for the `load(...)` line
and what the record leaves unread. `pf library find <words>` is there for a
name or an mpn. A library that keeps datasheets has the part's under
`<library>/datasheets/<mpn>/`; grep its `source.md` for a value the type
does not carry.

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

Query by kind and rating (`kind = 'contactor'`, a coil of `24 V DC`), by
maker, and by mpn when one is in mind. Try the words the maker uses: a
type's doc and designation are the maker's. Prefer a type that is there:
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
