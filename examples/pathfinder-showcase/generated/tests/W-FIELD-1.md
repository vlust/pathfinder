# W-FIELD-1 acceptance test (generated)

`pf export tests //harness/W-FIELD-1.star --tester han-12-bench`. Derived
from the harness module alone: it has its own boundary, so it can be tested
before it is anywhere near the stand. The tester loads this file; nobody
writes a fixture.

**Fixture:** Han-Modular 12 female at port A (mates W-FIELD-1.X1), Han-Modular
12 male at port B (mates W-FIELD-1.X2), 4-wire ohmmeter, 500 V insulation
tester. Cable length: 18 000 mm design estimate, 18 400 mm from the routing
overlay, 21 500 mm as built on unit 002 (`--unit STAND-1-002`).

## 1. Continuity (expected closed)

| # | from | to | via | max R @ 20 °C |
|---|---|---|---|---|
| 1 | A:1 | B:1 | W1 core p, 0.5 mm², WH | 0.71 Ω |
| 2 | A:2 | B:2 | W1 core n, 0.5 mm², BN | 0.71 Ω |
| 3 | A:3 | B:3 | W2 core p, 0.5 mm², WH | 0.71 Ω |
| 4 | A:4 | B:4 | W2 core n, 0.5 mm², BN | 0.71 Ω |
| 5 | A:5 | B:5 | W3 core out, 0.75 mm², WH | 0.48 Ω |
| 6 | A:6 | B:6 | W3 core ret, 0.75 mm², BN | 0.48 Ω |
| 7 | A:7 | B:7 | W4 core out, 0.75 mm², WH | 0.48 Ω |
| 8 | A:8 | B:8 | W4 core ret, 0.75 mm², BN | 0.48 Ω |
| 9 | A:shell | W1.shield | SP1 | 0.10 Ω |
| 10 | A:shell | W2.shield | SP1 | 0.10 Ω |

Max R = ρ·L/A with the as-built length when an overlay is given.

## 2. Isolation (expected open, > 100 MΩ @ 500 V)

Every pair of the 12 contacts at A not listed above, plus each contact to
shell, plus `B:shell` to `A:shell` (shield lands on the cabinet side only).
Contacts 9–12: open to everything, both ends. (Under the unit 002 overlay W5 lands on 9–10; regenerate with `--unit STAND-1-002` and rows 9–10 move to table 1.)

## 3. Mating

| face | expected | check |
|---|---|---|
| X1 | Han-Modular 12, male, backshell 09000005090 | keying, gender |
| X2 | Han-Modular 12, female, backshell 09000005090 | keying, gender |

## 4. Labels

`W-FIELD-1` at 200 mm and 17 800 mm from X1. Core markers per table 1.

Result is recorded against instance path `W-FIELD-1` of the unit's as-built
overlay when run with `--unit STAND-1-002`.
