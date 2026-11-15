"""Explicit circuit-to-physical-designation assignments for generic hardware."""

def allocation(fields, assigned):
    # None retains the logical names for older, unallocated designs.
    """Which physical designation each interface field is on: a contact, a
    terminal position, a core.

    Every field is assigned exactly once, each designation is a nonempty name
    without separators, and no two fields share one. With no assignment each
    field keeps its own name.

    Args:
      fields: the interface's fields, in order.
      assigned: field name to designation, or None.

    Examples:

    ```python
    pinout = allocation(ITF.fields, {"loop_p": "1", "loop_n": "2"})
    ```
    """
    if assigned == None:
        return {f: f for f in fields}
    if sorted(assigned.keys()) != sorted(fields):
        fail("allocation must cover every interface field exactly once")
    seen = {}
    for field in fields:
        pin = assigned[field]
        if type(pin) != "string" or not pin.strip():
            fail("allocation designations must be nonempty strings")
        if pin != pin.strip() or any([c in pin for c in ["/", ":", "#", ".", "\n", "\r", "\t"]]):
            fail("invalid physical designation: " + pin)
        if pin in seen:
            fail("duplicate physical designation: " + pin)
        seen[pin] = True
    return assigned
