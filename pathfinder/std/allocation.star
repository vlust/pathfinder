"""Explicit circuit-to-physical-designation assignments for generic hardware."""

def allocation(fields, assigned):
    # None retains the logical names for older, unallocated designs.
    """Which physical designation each interface field is on: a port, a
    terminal position, a core.

    Every field is assigned exactly once, each designation is a nonempty name
    without separators, and no two fields share one. With no assignment each
    field keeps its own name.

    Args:
      fields: the interface's fields, in order.
      assigned: field name to designation, or None.

    Examples:

    ```python
    ports = allocation(ITF.fields, {"loop_p": "1", "loop_n": "2"})
    ```
    """
    if assigned == None:
        return {f: f for f in fields}
    if sorted(assigned.keys()) != sorted(fields):
        fail("allocation must cover every interface field exactly once")
    seen = {}
    for field in fields:
        port = assigned[field]
        if type(port) != "string" or not port.strip():
            fail("allocation designations must be nonempty strings")
        if port != port.strip() or any([c in port for c in ["/", ":", "#", ".", "\n", "\r", "\t"]]):
            fail("invalid physical designation: " + port)
        if port in seen:
            fail("duplicate physical designation: " + port)
        seen[port] = True
    return assigned
