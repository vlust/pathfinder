"""Terminations: how conductor ends are finished, stated where they meet.

A ferrule is crimped onto a wire, but it is chosen by the clamp it goes into,
and two ends can share one. So a termination belongs to neither the wire nor
the terminal: it is parts applied to a set of conductor ends, optionally at a
port, stated in a module that sees all of those ends. It is not
connectivity: a twin ferrule and two ferrules clamped together are the same
circuit, so a termination adds no instance, port or net.

    load("@pf/terminations.star", "Ferrule", "TwinFerrule", "land", "terminate")
    load("@hardware/ferrules.star", "FERRULE_05", "TWIN_FERRULE_05")

    land(X1L.p3, TwinFerrule(TWIN_FERRULE_05, to = [coupler.us_p, coupler.up_p]))
    terminate(Ferrule(FERRULE_05, on = jb))

A termination names its ends one of three ways, or none:

- `ends`: the conductor end ports themselves, `W1.a`.
- `to`: the point at each conductor's other end. A wire a policy derived has
  no name in the sheet, but its far end does.
- `on`: nets, ports or interface instances; every conductor end on them
  inside this module. A form that takes one end makes one termination each.
- none, with `land`: every end landing at that port.

`land(at, ...)` states terminations made at a port; `terminate(...)` ones
made before the ends are landed, such as a bought harness's crimped leads.
Where an assembly has a wiring policy with a catalogue, every landing nobody
stated is terminated by rule; elsewhere an end on a port with a landing
table and no termination is a finding.
"""

def _ids(values, label):
    """Port or net ids from ports, nets, lists and interface instances."""
    if values == None:
        return []
    if type(values) not in ["list", "tuple"]:
        values = [values]
    out = []
    for value in values:
        kind = type(value)
        if kind in ["port", "net", "connection_end"]:
            out.append(value.id)
        elif kind == "bundle":
            out.extend(_ids([getattr(value, field) for field in dir(value)], label))
        elif kind in ["list", "tuple"]:
            out.extend(_ids(value, label))
        else:
            fail(label + " takes ends of connections, ports, nets or interface instances, got " + kind)
    return out

def _part(part):
    if type(part) != "dict" or "kind" not in part:
        fail("a termination part is a part record with a kind, such as Part(kind = \"ferrule\", ...)")
    return part

def Termination(form, parts = [], ends = None, to = None, on = None):
    """Parts applied to conductor ends, in a form a landing table names.

    The specific forms below are this with the form filled in. A termination
    names its ends one of three ways, or none, with `land`.

    Args:
      form: the landing form: `ferrule`, `twin-ferrule`, `crimp`, `lug`,
        `bare`, `plug`.
      parts: the parts applied, each a `Part(...)`.
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    terminate(Termination("solder", [SLEEVE], on = jb))
    ```
    """
    if type(form) != "string" or not form:
        fail("a termination needs a form such as \"ferrule\"")
    if type(parts) not in ["list", "tuple"]:
        parts = [parts]
    entry = {"form": form, "parts": [_part(p) for p in parts]}
    for key, value in [("ends", ends), ("to", to), ("on", on)]:
        ids = _ids(value, key)
        if ids:
            entry[key] = ids
    return entry

def Ferrule(part, ends = None, to = None, on = None):
    """One ferrule per end.

    Args:
      part: the ferrule, a `Part(...)`.
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    terminate(Ferrule(FERRULE_05, on = jb))
    ```
    """
    return Termination("ferrule", [part], ends = ends, to = to, on = on)

def TwinFerrule(part, ends = None, to = None, on = None):
    """One ferrule taking two ends.

    Args:
      part: the twin ferrule, a `Part(...)`.
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    land(X1L.p3, TwinFerrule(TWIN_FERRULE_05, to = [coupler.us_p, coupler.up_p]))
    ```
    """
    return Termination("twin-ferrule", [part], ends = ends, to = to, on = on)

def Crimp(*parts, ends = None, to = None, on = None):
    """A crimp contact, and its seal or anything crimped with it, per end.

    Args:
      *parts: the port and what is crimped with it.
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    terminate(Crimp(CONTACT, SEAL, ends = [w1.a, w2.a]))
    ```
    """
    return Termination("crimp", list(parts), ends = ends, to = to, on = on)

def Lug(part, ends = None, to = None, on = None):
    """A ring or fork lug per end.

    Args:
      part: the lug, a `Part(...)`.
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    land(stud.PE, Lug(RING_M6, to = [bond.a]))
    ```
    """
    return Termination("lug", [part], ends = ends, to = to, on = on)

def Bare(ends = None, to = None, on = None):
    """Stripped and landed as it is: a solid conductor in a push-in clamp.

    Args:
      ends: the conductor end ports themselves, `W1.a`.
      to: the point at each conductor's other end, for a wire a policy derived
        and so has no name in the sheet.
      on: nets, ports or interface instances; every conductor end on them
        inside this module.

    Examples:

    ```python
    land(x1.p1, Bare(ends = [w1.a]))
    ```
    """
    return Termination("bare", [], ends = ends, to = to, on = on)

def CavityPlug(part):
    """A plug in a cavity no wire uses. It terminates a port, not an end.

    Args:
      part: the plug, a `Part(...)`.

    Examples:

    ```python
    land(x1.face4, CavityPlug(PLUG))
    ```
    """
    return Termination("plug", [part])

def land(at, *terminations):
    """Terminations made where the ends land, at the port `at`.

    A termination that names no ends finishes every end landing there. It is
    stated in a module that sees all of those ends, and billed to the lowest
    assembly that holds them.

    Args:
      at: the port, a port.
      *terminations: what is made there.

    Examples:

    ```python
    land(X1L.p3, TwinFerrule(TWIN_FERRULE_05, to = [coupler.us_p, coupler.up_p]))
    ```
    """
    if type(at) != "port":
        fail("land takes the port the ends land on, a port")
    for termination in terminations:
        aspect("terminations", termination | {"at": at.id}, append = True)

def terminate(*terminations):
    """Terminations made before the ends are landed anywhere, such as a bought
    harness's crimped leads.

    Args:
      *terminations: what is made.

    Examples:

    ```python
    terminate(Ferrule(FERRULE_05, on = jb))
    ```
    """
    for termination in terminations:
        aspect("terminations", termination, append = True)
