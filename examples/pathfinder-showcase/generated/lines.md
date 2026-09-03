# STAND-1 line list (generated, fluidic domain)

`pf export lines //plant.star`. One row per fluidic segment; one node per
connected volume. Node ids are derived and change when topology does; tags
do not.

| line | from | to | DN | PN | length | material | node |
|---|---|---|---|---|---|---|---|
| L-001 | GN2-SUPPLY | HV-001.a | 6 | 250 | 1500 mm | 1.4571 | F1 |
| L-002 | HV-001.b | PR-100.inlet | 6 | 250 | 400 mm | 1.4571 | F2 |
| L-003 | PR-100.outlet | FV-201.a | 6 | 40 | 600 mm | 1.4571 | F3 |
| L-004 | FV-201.b | TK-100.N1 | 6 | 40 | 800 mm | 1.4571 | F4 |
| L-005 | TK-100.N4 | VV-202.a | 6 | 40 | 500 mm | 1.4571 | F4 |
| L-006 | VV-202.b | VENT | 10 | 40 | 3000 mm | 1.4571 | F5 |

Nodes: F1 `{GN2-SUPPLY, HV-001.a}` · F2 `{HV-001.b, PR-100.inlet}` · F3 `{PR-100.outlet, FV-201.a}` ·
F4 `{FV-201.b, TK-100.N1, TK-100.N2, TK-100.N3, TK-100.N4, PT-101, TT-101, VV-202.a}` · F5 `{VV-202.b, VENT}`

Conditional passages (not merged, shown for the isolation query):
`HV-001: F1 ⇒ F2 when manual(open)` · `FV-201: F3 ⇒ F4 when energised(coil)` · `VV-202: F4 ⇒ F5 when energised(coil)`

Checks passed: PN agreement on every node; medium GN2 on every node; PN250 does not reach PN40 equipment except through PR-100.
