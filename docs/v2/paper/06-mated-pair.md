# 06 · Two housings, one wrong key, wires that do not fit

**Stresses:** mated pairs derived from wiring with no `mate()` call;
compatibility as a check, never an error; contact fit; what v1's
`terminations` map was for and whether it is needed.

## Hardware

`examples/harnessing/mating`: a demo-4 plug X1 and receptacle X2 wired face
to face, with three wires crimped into the plug's cavities 1 to 3 (one that
fits, one too thick, one whose insulation diameter nobody recorded) and
cavity 4's contact never specified. A second pair X3 and X4 of the same family
with the same contact count, opposite genders, and different keys.

## Authoring

```python
M = Mated("M")
plug = DemoPlug("X1", face1 = M.c1, face2 = M.c2, face3 = M.c3, face4 = M.c4)
socket = DemoReceptacle("X2", face1 = M.c1, face2 = M.c2, face3 = M.c3, face4 = M.c4)
ThinWire("W1", length = mm(400), a = plug.back1)
ThickWire("W2", length = mm(400), a = plug.back2)
UnmeasuredWire("W3", length = mm(400), a = plug.back3)
Wrong = Mated("W")
keyed = DemoPlugKeyB("X3", face1 = Wrong.c1, …)
other = DemoReceptacle("X4", face1 = Wrong.c1, …)
Harness("MATED-PAIR")
```

The two `mate(plug, "male")` lines are gone. The housing type carries
everything:

```python
def demo_housing(role, key = "A", contacts = CAVITIES, missing_contact = None, insulation = (mm(1.3), mm(2.1))):
    return ComponentType("hardware.Demo4.%s.%s" % (role, key),
        pins = {"face1": Pin("face.1", Net), …, "back1": Pin("back.1", Net), …},
        nets = [["face.1", "back.1"], ["face.2", "back.2"], ["face.3", "back.3"], ["face.4", "back.4"]],
        part = {"kind": "demo-4-" + role, "key": key},
        mating = {"face": ["face.1", "face.2", "face.3", "face.4"],
                  "family": "demo-4", "role": role, "key": key,
                  "mates_with": ["demo-4/%s/%s" % (opposite, key)],
                  "correspondence": {"1": "1", "2": "2", "3": "3", "4": "4"},
                  "contacts": {cavity: ContactSpec(…) for cavity in contacts if cavity != missing_contact}})
```

v1's mating interface also had `terminations = {cavity: "back." + cavity}`,
recording which port the wire is crimped into. In v2 the net already says it:
cavity 1's contact is the net `[face.1, back.1]`, the face port is the one
listed in `mating.face`, and the other port of the net is the crimp end.
`terminations` was a second statement of the same fact and is dropped.

## Records

Nothing beyond components, ports and nets, plus one `mating` aspect
per housing that the kernel stores unread.

## Derived, by the connector library

**Mates.** For each component with a mating aspect, take its face ports and
their nets. Two components whose face nets coincide one for one form a pair.

| Pair | Face nets shared | Genders |
|---|---|---|
| X1, X2 | c1, c2, c3, c4 | plug, receptacle |
| X3, X4 | W.c1 … W.c4 | plug, receptacle |

Both are pairs *as wired*. Whether they are pairs *as products* is the next
question.

**Compatibility.**

| Pair | Check | Outcome | Why |
|---|---|---|---|
| X1, X2 | family and key | pass | X1 states it mates `demo-4/receptacle/A`; X2 is that; X2 states the converse |
| X1, X2 | correspondence | pass | both say cavity n meets cavity n, and the shared nets agree |
| X3, X4 | family and key | **fail** | X3 is key B and mates only `demo-4/receptacle/B`; X4 is key A |

In v1 a same-gender pair or a disagreeing pinout was an evaluation error. Here
every outcome is a finding, so the wrong-key harness still builds, draws, and
reports itself unbuildable. That is the kernel's own rule applied to its own
former exception.

**Contact fit.** For each of X1's contact nets that has a contact spec: find the wire
whose port shares a net with the crimp end.

| Cavity | Wire | Outcome | Why |
|---|---|---|---|
| 1 | W1, 0.5 mm², insulation 1.6 mm | pass | 0.5 accepted; 1.6 within 1.3 to 2.1 |
| 2 | W2, 2.5 mm², insulation 3.4 mm | **fail** | 2.5 not in [0.5, 0.75] |
| 3 | W3, 0.5 mm², insulation unrecorded | insufficient | gauge accepted; insulation unknown |
| 4 | nothing wired | not applicable | and the contact was never specified, which is a separate insufficient on the housing |

**Pinout disagreement** (the v1 check that became an error): X1's pinout
aspect says `loop_p: 1`, X2's says `loop_p: 2`, and both face.1 share a net.
That is a finding "pin allocations disagree", and it is also the only kind of
error the two-housing form can have, because the nets themselves cannot
disagree.

## Verdict

Nothing new. One aspect field (`terminations`) and one builtin (`mate`) were
redundant with the contact's net. Every rule became a check, including the two v1 kept
as errors.
