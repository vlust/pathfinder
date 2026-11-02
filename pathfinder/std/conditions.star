"""Conditions: when a part's own net joins its pins.

A relay's contact, a valve's seat and a switch join their pins only in a
state. Such a net carries a condition:

    load("@pf/conditions.star", "Not", "energised", "state")

    Relay = ComponentType("hardware.Relay1CO",
        pins = {"A1": Net, "A2": Net, "11": Net, "12": Net, "14": Net},
        nets = [
            {"name": "nc", "ports": ["11", "12"], "when": Not(energised("A1", "A2"))},
            {"name": "no", "ports": ["11", "14"], "when": energised("A1", "A2")},
        ])
    HandValve = ComponentType("hardware.IsolationValve", pins = {"a": Line, "b": Line},
        states = {"open": True},
        nets = [{"ports": ["a", "b"], "when": state("open")}])

The kernel stores a condition and never reads it: a node is what is always
joined. What is joined in a state, the as-shipped one or any other, and
which output actuates which contact, are derived above it.

- `energised(a, b)`: the coil between pins a and b carries current. A coil is
  de-energised as shipped.
- `state(name)`: one of the type's `states`, as the instance has it: its
  as-shipped value is the instance's attribute of that name.
- `Not(c)`, `All(c, ...)`, `Any(c, ...)`.

A requirement can be checked in a state rather than as built:

    require("isolated", at = [gn2.port, tank.N1], assume = [Assume(hv, open = False)])
"""

def energised(a, b):
    """The coil between pins `a` and `b` is energised."""
    if type(a) != "string" or type(b) != "string" or a == b:
        fail("energised names a coil's two pins")
    return {"energised": [a, b]}

def state(name):
    """The part is in its state `name`, one of the type's `states`."""
    if type(name) != "string" or not name:
        fail("state names one of the type's states")
    return {"state": name}

def Not(condition):
    return {"not": condition}

def All(*conditions):
    if not conditions:
        fail("All takes at least one condition")
    return {"all": list(conditions)}

def Any(*conditions):
    if not conditions:
        fail("Any takes at least one condition")
    return {"any": list(conditions)}

def Assume(instance, **states):
    """A state to check a requirement in: `Assume(hv, open = False)`,
    `Assume(k12, energised = True)`. Pass a list of them as `assume` to
    `require("connected", ...)` or `require("isolated", ...)`."""
    if type(instance) not in ["component", "module_instance"]:
        fail("Assume takes a component and its states")
    if not states or not all([type(v) == "bool" for v in states.values()]):
        fail("Assume takes at least one state, each True or False")
    return {"instance": instance, "states": states}
