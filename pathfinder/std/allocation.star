"""Explicit circuit-to-physical-designation assignments for generic hardware."""

def allocation(fields, assigned):
    # None retains the logical names for older, unallocated designs.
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
