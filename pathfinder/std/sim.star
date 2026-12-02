"""What a simulation puts in a part's place, as library data on its type.

A type states its `model` with `Model(...)`: one `Behaviour` per domain it
is simulated in, each a class of the PF Modelica library with its
connectors bound to the type's markings, and what each of the type's
circuits is to a simulation that leaves the electrical domain out. A device
states its `device` with `Device(...)`: its channels, each the pins one
signal is read or driven on. `pf sim build` reads both; nothing else does.

A part with no behaviour in a simulated domain behaves as its own nets
say: the ports they join are one, every other port is open. A terminal, a
connector, a splice and a tee need no model.

Parameter values are numbers in SI units, quantities (`bar(6)`, `mm(800)`,
`ohm(60)`, `A(0.4)`), an instance's attribute (`attribute("volume_l",
scale = 0.001)`), or a property of the medium on the part's line
(`from_medium("rho")`). A value no datasheet gave is stated with a comment
that says it is assumed.
"""

def _quantity(value, unit):
    if type(value) not in ["int", "float"]:
        fail("%s expects a number; got %s" % (unit, type(value)))
    return {"value": value, "unit": unit}

def ohm(value):
    """A resistance in ohm, a quantity like `mm`.

    Args:
      value: the number of ohm.

    Examples:

    ```python
    params = {"R": ohm(60)}
    ```
    """
    return _quantity(value, "ohm")

def A(value):
    """A current in ampere, a quantity like `mm`.

    Args:
      value: the number of ampere.

    Examples:

    ```python
    params = {"pull_in": A(0.4)}
    ```
    """
    return _quantity(value, "A")

def V(value):
    """A voltage in volt, a quantity like `mm`.

    Args:
      value: the number of volt.

    Examples:

    ```python
    params = {"U": V(28)}
    ```
    """
    return _quantity(value, "V")

def K(value):
    """A temperature in kelvin, a quantity like `mm`.

    Args:
      value: the number of kelvin.

    Examples:

    ```python
    params = {"T_amb": K(293.15)}
    ```
    """
    return _quantity(value, "K")

def s(value):
    """A time in seconds, a quantity like `mm`.

    Args:
      value: the number of seconds.

    Examples:

    ```python
    params = {"tau": s(0.05)}
    ```
    """
    return _quantity(value, "s")

def attribute(name, scale = 1.0):
    """A parameter value read from the instance: its attribute `name`, in SI,
    times `scale`.

    Args:
      name: an attribute the type declares.
      scale: what the attribute's number is multiplied by: 0.001 for litres
        to cubic metres.

    Examples:

    ```python
    params = {"V": attribute("volume_l", scale = 0.001), "p_set": attribute("pressure")}
    ```
    """
    if type(name) != "string" or not name:
        fail("attribute names one of the type's attributes")
    if type(scale) not in ["int", "float"]:
        fail("attribute scale is a number")
    return {"attribute": name, "scale": scale}

_PROPERTIES = ["rho", "R_gas", "T_boil", "h_vap"]

def from_medium(property):
    """A parameter value read from the medium on the part's line: the medium
    its supply states, wherever the line runs.

    Args:
      property: `rho` (liquid density, kg/m3), `R_gas` (specific gas
        constant of the vapour, J/kg/K), `T_boil` (normal boiling point, K)
        or `h_vap` (latent heat, J/kg).

    Examples:

    ```python
    params = {"rho": from_medium("rho")}
    ```
    """
    if property not in _PROPERTIES:
        fail("a medium has %s; got %r" % (", ".join(_PROPERTIES), property))
    return {"medium": property}

def Medium(name, rho, R_gas, T_boil, h_vap, source = ""):
    """A fluid as a simulation needs it: a liquid at its normal boiling point
    and its vapour.

    Args:
      name: what it is called.
      rho: liquid density at the normal boiling point, kg/m3.
      R_gas: specific gas constant of the vapour, J/kg/K.
      T_boil: normal boiling point, K.
      h_vap: latent heat of vaporisation, J/kg.
      source: where the numbers come from.

    Examples:

    ```python
    LOX = Medium("liquid oxygen", rho = 1141, R_gas = 259.8, T_boil = 90.19, h_vap = 213e3)
    ```
    """
    for key, value in [("rho", rho), ("R_gas", R_gas), ("T_boil", T_boil), ("h_vap", h_vap)]:
        if type(value) not in ["int", "float"] or value <= 0:
            fail("Medium %s: %s is a positive number in SI" % (name, key))
    return {"name": name, "rho": rho, "R_gas": R_gas, "T_boil": T_boil, "h_vap": h_vap} | (
        {"source": source} if source else {})

def Behaviour(cls, ports = {}, params = {}, inputs = [], outputs = [], show = {}):
    """One domain's behaviour of a type: a PF Modelica class in its place.

    Args:
      cls: the class's full name in the PF library, `PF.Fluid.SolenoidValve`.
      ports: each connector of the class to the type's marking it sits on.
      params: each parameter of the class to its value.
      inputs: the class's input variables another domain of the same part
        produces, or a channel drives.
      outputs: the class's output variables another domain of the same part
        consumes.
      show: a display role to the variable that shows it: `position` (0 to
        1), `level` (0 to 1), `pressure`, `temperature`, `flow`, `on`.

    Examples:

    ```python
    Behaviour("PF.Fluid.SolenoidValve", ports = {"a": "a", "b": "b"},
        params = {"Kv": 2}, inputs = ["drive"], show = {"position": "pos"})
    ```
    """
    if type(cls) != "string" or not cls.startswith("PF."):
        fail("a behaviour names a class of the PF library, such as PF.Fluid.Tube; got %r" % cls)
    for label, value in [("ports", ports), ("params", params), ("show", show)]:
        if type(value) != "dict":
            fail("%s: %s is a dictionary" % (cls, label))
    for label, value in [("inputs", inputs), ("outputs", outputs)]:
        if type(value) != "list" or not all([type(v) == "string" for v in value]):
            fail("%s: %s is a list of variable names" % (cls, label))
    for connector, marking in ports.items():
        if type(marking) != "string":
            fail("%s: connector %s sits on one marking, a string" % (cls, connector))
    roles = ["position", "level", "pressure", "temperature", "flow", "on"]
    for role in show:
        if role not in roles:
            fail("%s: show takes the roles %s; got %r" % (cls, ", ".join(roles), role))
    return {"class": cls, "ports": dict(ports), "params": dict(params), "inputs": list(inputs),
            "outputs": list(outputs), "show": dict(show)}

def Model(fluidic = None, electrical = None, circuits = {}, medium = None):
    """A type's `model` aspect: its behaviour in each domain, what its
    circuits are to a simulation without the electrical domain, and the
    medium it puts on its line, where it is a supply.

    Within one part, an output of one domain's behaviour feeds the input of
    the same name of the other's: a coil's `drive` opens the valve.

    Args:
      fluidic: the fluid behaviour, `Behaviour(...)`.
      electrical: the electrical behaviour, `Behaviour(...)`.
      circuits: each circuit parameter of the type to `Drive`, `Measure`,
        `Pt100` or `Contact`.
      medium: the `Medium(...)` a supply puts on its line.

    Examples:

    ```python
    model = Model(fluidic = Behaviour("PF.Fluid.SolenoidValve", ...),
        electrical = Behaviour("PF.Electrical.Coil", ...), circuits = {"coil": Drive("drive")})
    ```
    """
    record = {}
    for key, value in [("fluidic", fluidic), ("electrical", electrical)]:
        if value != None:
            if type(value) != "dict" or "class" not in value:
                fail("Model %s takes a Behaviour(...)" % key)
            record[key] = value
    if type(circuits) != "dict" or not all([type(c) == "dict" and "kind" in c for c in circuits.values()]):
        fail("Model circuits maps a circuit parameter to Drive, Measure, Pt100 or Contact")
    if circuits:
        record["circuits"] = dict(circuits)
    if medium != None:
        if type(medium) != "dict" or "rho" not in medium:
            fail("Model medium takes a Medium(...)")
        record["medium"] = medium
    return record

def _variable(kind, variable):
    if type(variable) != "string" or not variable:
        fail("%s names the coupling variable it carries" % kind)
    return {"kind": kind, "variable": variable}

def Drive(variable):
    """A circuit that drives the part: energised is 1, `variable` the input
    of its behaviour that it sets. A valve's coil.

    Args:
      variable: the coupling variable.

    Examples:

    ```python
    circuits = {"coil": Drive("drive")}
    ```
    """
    return _variable("drive", variable)

def Measure(variable, lo, hi):
    """A 4-20 mA loop that carries `variable` linearly: `lo` at 4 mA, `hi`
    at 20 mA, in the unit of the signal an operator reads.

    Args:
      variable: the coupling variable, in SI.
      lo: the value at 4 mA, a quantity or a number in SI.
      hi: the value at 20 mA.

    Examples:

    ```python
    circuits = {"loop": Measure("pv", lo = bar(0), hi = bar(16))}
    ```
    """
    return _variable("measure", variable) | {"lo": lo, "hi": hi}

def Pt100(variable):
    """A Pt100 element: a resistance that carries the temperature
    `variable`, in kelvin.

    Args:
      variable: the coupling variable.

    Examples:

    ```python
    circuits = {"rtd": Pt100("T")}
    ```
    """
    return _variable("pt100", variable)

def Contact(variable):
    """A switch a digital input reads: `variable` is 1 closed, and someone
    sets it by hand.

    Args:
      variable: the coupling variable.

    Examples:

    ```python
    circuits = {"contact": Contact("closed")}
    ```
    """
    return _variable("contact", variable)

def Channel(circuit, **fields):
    """One channel of a device: the interface it speaks and the marking each
    field is on. Pass an interface and its fields, or one of the type's own
    circuit parameters, `Pins(...)`, as it stands.

    The interface says what the channel is: `DigitalOut24V` is set and read
    back, `DigitalIn24V` read as 0 or 1, `Loop420` read in ampere, `Rtd2Wire`
    read in ohm.

    Args:
      circuit: an interface, such as `Loop420`, or a `Pins(...)` record.
      **fields: each field of the interface to the marking it is on; a
        channel may give fewer fields than the interface has.

    Examples:

    ```python
    channels = {"lox_p": Channel(Loop420, p = "LOX.P+", n = "LOX.P-")}
    ```
    """
    if type(circuit) == "dict" and "circuit" in circuit:
        if fields:
            fail("a channel from a circuit parameter takes its fields from it")
        return {"interface": circuit["circuit"].name, "fields": dict(circuit["fields"])}
    if type(circuit) != "interface":
        fail("a channel takes an interface, such as Loop420, or a Pins(...) record; got " + type(circuit))
    extra = [f for f in fields if f not in circuit.fields]
    if extra:
        fail("%s has no field %s; it has %s" % (circuit.name, ", ".join(extra), ", ".join(circuit.fields)))
    if not fields or not all([type(m) == "string" and m for m in fields.values()]):
        fail("a %s channel names the marking of each field it has" % circuit.name)
    return {"interface": circuit.name, "fields": dict(fields)}

def Device(channels):
    """A type's `device` aspect: its channels, by name.

    Args:
      channels: each channel's name to `Channel(...)`.

    Examples:

    ```python
    device = Device(channels = {"lox_fill": Channel(DigitalOut24V, out = "LOX.FILL", ret = "LOX.RET")})
    ```
    """
    if type(channels) != "dict" or not channels:
        fail("a device has channels, a dictionary of Channel(...)")
    for name, channel in channels.items():
        if type(channel) != "dict" or "interface" not in channel:
            fail("device channel %s is a Channel(...)" % name)
    return {"channels": dict(channels)}
