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
`ohm(60)`, `A(0.4)`, `deg(30)`, `lpm(16)`), an instance's attribute
(`attribute("volume_l", scale = 0.001)`), or a property of the medium on
the part's line (`from_medium("rho")`). A value no datasheet gave is stated
with a comment that says it is assumed.

Four domains: a part's `fluidic`, `electrical` and `mechanical` behaviours
sit on its ports, pins and mounts; its `function` sits on none, and is what
it does that no physical network carries, a drive's ramp. Behaviours of one
part are coupled by their variables' names, or as `inputs` maps them.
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

def kg(value):
    """A mass in kilograms, a quantity like `mm`.

    Args:
      value: the number of kilograms.

    Examples:

    ```python
    params = {"m": kg(60)}
    ```
    """
    return _quantity(value, "kg")

def N(value):
    """A force in newtons, a quantity like `mm`.

    Args:
      value: the number of newtons.

    Examples:

    ```python
    params = {"F_c": N(200)}
    ```
    """
    return _quantity(value, "N")

def kN(value):
    """A force in kilonewtons, a quantity like `mm`.

    Args:
      value: the number of kilonewtons.

    Examples:

    ```python
    params = {"F_max": kN(78)}
    ```
    """
    return _quantity(value, "kN")

def Nm(value):
    """A torque in newton metres, a quantity like `mm`.

    Args:
      value: the number of newton metres.

    Examples:

    ```python
    params = {"T_n": Nm(26)}
    ```
    """
    return _quantity(value, "N.m")

def Hz(value):
    """A frequency in hertz, a quantity like `mm`.

    Args:
      value: the number of hertz.

    Examples:

    ```python
    params = {"f_max": Hz(50)}
    ```
    """
    return _quantity(value, "Hz")

def rpm(value):
    """A speed of rotation in revolutions per minute, a quantity like `mm`;
    in SI it is radians per second.

    Args:
      value: the number of revolutions per minute.

    Examples:

    ```python
    params = {"w_max": rpm(1500)}
    ```
    """
    return _quantity(value, "rpm")

def kW(value):
    """A power in kilowatts, a quantity like `mm`.

    Args:
      value: the number of kilowatts.

    Examples:

    ```python
    params = {"P_n": kW(4)}
    ```
    """
    return _quantity(value, "kW")

def lpm(value):
    """A volume flow in litres per minute, a quantity like `mm`; in SI it is
    cubic metres per second.

    Args:
      value: the number of litres per minute.

    Examples:

    ```python
    params = {"Q_nom": lpm(16)}
    ```
    """
    return _quantity(value, "l/min")

def rad(value):
    """An angle in radians, a quantity like `mm`; `deg` is the builtin in
    degrees.

    Args:
      value: the number of radians.

    Examples:

    ```python
    params = {"offset": rad(0.5)}
    ```
    """
    return _quantity(value, "rad")

def attribute(name, scale = 1.0, plus = None):
    """A parameter value read from the instance: its attribute `name`, in SI,
    times `scale`, plus `plus`.

    Args:
      name: an attribute the type declares.
      scale: what the attribute's number is multiplied by: 0.001 for litres
        to cubic metres.
      plus: a quantity added after scaling, in the attribute's dimension: a
        cylinder's eye-to-eye length retracted is its data sheet's fixed
        length plus the stroke the instance orders,
        `attribute("stroke", plus = mm(550))`.

    Examples:

    ```python
    params = {"V": attribute("volume_l", scale = 0.001), "p_set": attribute("pressure")}
    ```
    """
    if type(name) != "string" or not name:
        fail("attribute names one of the type's attributes")
    if type(scale) not in ["int", "float"]:
        fail("attribute scale is a number")
    if plus == None:
        return {"attribute": name, "scale": scale}
    if not hasattr(plus, "unit") and type(plus) not in ["int", "float"]:
        fail("attribute plus is a quantity, mm(550), or a number in SI")
    return {"attribute": name, "scale": scale, "plus": plus}

_PROPERTIES = ["rho", "R_gas", "T_boil", "h_vap", "K", "mu"]

def from_medium(property):
    """A parameter value read from the medium on the part's line: the medium
    its supply states, wherever the line runs.

    Args:
      property: `rho` (liquid density, kg/m3), `R_gas` (specific gas
        constant of the vapour, J/kg/K), `T_boil` (normal boiling point, K),
        `h_vap` (latent heat, J/kg), `K` (bulk modulus, Pa) or `mu`
        (dynamic viscosity, Pa.s). A medium that does not state the
        property is an error at the part that reads it.

    Examples:

    ```python
    params = {"rho": from_medium("rho"), "K": from_medium("K")}
    ```
    """
    if property not in _PROPERTIES:
        fail("a medium has %s; got %r" % (", ".join(_PROPERTIES), property))
    return {"medium": property}

def Medium(name, rho, R_gas = None, T_boil = None, h_vap = None, K = None, mu = None, source = ""):
    """A fluid as a simulation needs it: a liquid's density, and what else
    its source states. A cryogen states its boiling point, latent heat and
    the vapour's gas constant; a hydraulic oil its bulk modulus and
    viscosity. Every number is in SI, at the state the model holds it at
    (a cryogen at its normal boiling point, an oil at its working
    temperature), which `source` says.

    Args:
      name: what it is called.
      rho: liquid density, kg/m3.
      R_gas: specific gas constant of the vapour, J/kg/K.
      T_boil: normal boiling point, K.
      h_vap: latent heat of vaporisation, J/kg.
      K: bulk modulus of the liquid, Pa: what a tube's and a chamber's
        compliance are made of.
      mu: dynamic viscosity, Pa.s: what a tube's resistance is made of.
      source: where the numbers come from.

    Examples:

    ```python
    LOX = Medium("liquid oxygen", rho = 1141, R_gas = 259.8, T_boil = 90.19, h_vap = 213e3)
    OIL = Medium("ISO VG 46 at 40 °C", rho = 870, K = 1.4e9, mu = 0.040)
    ```
    """
    record = {"name": name}
    for key, value in [("rho", rho), ("R_gas", R_gas), ("T_boil", T_boil), ("h_vap", h_vap),
                       ("K", K), ("mu", mu)]:
        if value == None and key != "rho":
            continue
        if type(value) not in ["int", "float"] or value <= 0:
            fail("Medium %s: %s is a positive number in SI" % (name, key))
        record[key] = value
    return record | ({"source": source} if source else {})

def Behaviour(cls, ports = {}, params = {}, inputs = [], outputs = [], show = {}, start = {}):
    """One domain's behaviour of a type: a PF Modelica class in its place.

    Args:
      cls: the class's full name in the PF library, `PF.Fluid.SolenoidValve`.
      ports: each connector of the class to the type's marking it sits on.
      params: each parameter of the class to its value.
      inputs: the class's input variables another domain of the same part
        produces, or a channel drives: a list of names, each the same
        variable of another behaviour, or a dictionary of an input to the
        variable it is, `{"closed": "clogged"}`, where the two classes name
        one quantity differently.
      outputs: the class's output variables another domain of the same part
        consumes.
      show: a display role to the variable that shows it: `position` (0 to
        1), `level` (0 to 1), `pressure`, `temperature`, `flow`, `on`,
        `speed`, `angle`, `stroke`, `force`, `spool` (-1 to 1), `frequency`,
        `power`.
      start: a variable's start value, as a parameter value is given: a
        pivot's `angle` from the instance's `attribute("angle")`. An
        attribute the instance leaves out states nothing, and a run's
        `start` wins.

    Examples:

    ```python
    Behaviour("PF.Fluid.SolenoidValve", ports = {"a": "a", "b": "b"},
        params = {"Kv": 2}, inputs = ["drive"], show = {"position": "pos"})
    ```
    """
    if type(cls) != "string" or not cls.startswith("PF."):
        fail("a behaviour names a class of the PF library, such as PF.Fluid.Tube; got %r" % cls)
    for label, value in [("ports", ports), ("params", params), ("show", show), ("start", start)]:
        if type(value) != "dict":
            fail("%s: %s is a dictionary" % (cls, label))
    if type(inputs) == "dict":
        if not all([type(k) == "string" and type(v) == "string" for k, v in inputs.items()]):
            fail("%s: inputs maps an input to the variable it is, both names" % cls)
    elif type(inputs) != "list" or not all([type(v) == "string" for v in inputs]):
        fail("%s: inputs is a list of variable names, or a dictionary of an input to a variable" % cls)
    if type(outputs) != "list" or not all([type(v) == "string" for v in outputs]):
        fail("%s: outputs is a list of variable names" % cls)
    for connector, marking in ports.items():
        if type(marking) != "string":
            fail("%s: connector %s sits on one marking, a string" % (cls, connector))
    roles = ["position", "level", "pressure", "temperature", "flow", "on", "speed", "angle",
             "stroke", "force", "spool", "frequency", "power"]
    for role in show:
        if role not in roles:
            fail("%s: show takes the roles %s; got %r" % (cls, ", ".join(roles), role))
    return {"class": cls, "ports": dict(ports), "params": dict(params),
            "inputs": dict(inputs) if type(inputs) == "dict" else list(inputs),
            "outputs": list(outputs), "show": dict(show)} | ({"start": dict(start)} if start else {})

def Model(fluidic = None, electrical = None, mechanical = None, function = None, circuits = {}, medium = None):
    """A type's `model` aspect: its behaviour in each domain, what its
    circuits are to a simulation without the electrical domain, and the
    medium it puts on its line, where it is a supply.

    Within one part, an output of one domain's behaviour feeds the input of
    the same name of the other's: a coil's `drive` opens the valve, a
    cylinder's stroke `s` is its chambers' volume.

    Args:
      fluidic: the fluid behaviour, `Behaviour(...)`, on the type's ports.
      electrical: the electrical behaviour, on its pins: simulated only at
        the depths that simulate the wiring.
      mechanical: the mechanical behaviour, on its mounts: a body, a
        pivot, a cylinder's force between its eyes, a motor's shaft.
      function: what the part does that is in no network, a behaviour with
        no connectors, always simulated: a drive's ramp and ready signal,
        its output frequency.
      circuits: each circuit parameter of the type to `Drive`, `Measure`,
        `Pt100`, `Contact`, `Command`, `Status`, `Feed` or `Fed`.
      medium: the `Medium(...)` a supply puts on its line.

    Examples:

    ```python
    model = Model(fluidic = Behaviour("PF.Fluid.SolenoidValve", ...),
        electrical = Behaviour("PF.Electrical.Coil", ...), circuits = {"coil": Drive("drive")})
    ```
    """
    record = {}
    for key, value in [("fluidic", fluidic), ("electrical", electrical), ("mechanical", mechanical),
                       ("function", function)]:
        if value != None:
            if type(value) != "dict" or "class" not in value:
                fail("Model %s takes a Behaviour(...)" % key)
            record[key] = value
    if type(circuits) != "dict" or not all([type(c) == "dict" and "kind" in c for c in circuits.values()]):
        fail("Model circuits maps a circuit parameter to Drive, Measure, Pt100, Contact, Command, Status, Feed or Fed")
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
      lo: the value at 4 mA, a quantity, a number in SI, or an attribute of
        the instance, `attribute("stroke")`; a bare 0 takes the other end's
        unit.
      hi: the value at 20 mA.

    Examples:

    ```python
    circuits = {"loop": Measure("pv", lo = bar(0), hi = bar(16))}
    circuits = {"sensor": Measure("s", lo = 0, hi = attribute("stroke"))}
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

def Command(variable, lo, hi, v_lo = None, v_hi = None):
    """A voltage input that carries `variable` linearly: `lo` at `v_lo`, `hi`
    at `v_hi`. A proportional valve's ±10 V command, a drive's 0-10 V speed
    reference. The mirror of `Measure`, read by an analog output channel.

    Args:
      variable: the coupling variable it commands, in SI.
      lo: the value at `v_lo`, a quantity, a number in SI, or `attribute(...)`.
      hi: the value at `v_hi`.
      v_lo: the voltage of `lo`, `V(-10)` unless given.
      v_hi: the voltage of `hi`, `V(10)` unless given.

    Examples:

    ```python
    circuits = {"command": Command("command", lo = -1, hi = 1)}
    circuits = {"reference": Command("ref", lo = 0, hi = 1, v_lo = V(0), v_hi = V(10))}
    ```
    """
    return _variable("command", variable) | {"lo": lo, "hi": hi,
        "v_lo": V(-10) if v_lo == None else v_lo, "v_hi": V(10) if v_hi == None else v_hi}

def Status(variable):
    """A contact a digital input reads whose state the model computes: 1
    closed. A drive's ready relay, a filter's clogging switch. Unlike
    `Contact`, nobody sets it by hand. Where the electrical behaviour's
    input is named otherwise than the variable, its `inputs` maps them:
    `inputs = {"closed": "clogged"}`.

    Args:
      variable: the coupling variable, 1 closed.

    Examples:

    ```python
    circuits = {"clogged": Status("clogged")}
    ```
    """
    return _variable("status", variable)

def Feed(variable):
    """The power a part puts out on a three-phase circuit, `variable` its
    frequency: a drive's motor terminals. It is not simulated as a waveform:
    the compile traces it along the design's wiring to the `Fed` circuit it
    reaches, and where all three phases arrive, the fed part's input is this
    part's variable.

    Args:
      variable: the variable the power carries, the output frequency.

    Examples:

    ```python
    circuits = {"motor": Feed("f")}
    ```
    """
    return _variable("feed", variable)

def Fed(variable):
    """The power a part takes on a three-phase circuit, `variable` the input
    it is fed at: a motor's winding. Fed by the `Feed` all its phases reach;
    a phase that does not arrive leaves it unfed, and a finding says which.

    Args:
      variable: the input of its behaviour the power sets.

    Examples:

    ```python
    circuits = {"winding": Fed("f")}
    ```
    """
    return _variable("fed", variable)

def Channel(circuit, **fields):
    """One channel of a device: the interface it speaks and the marking each
    field is on. Pass an interface and its fields, or one of the type's own
    circuit parameters, `Pins(...)`, as it stands.

    The interface says what the channel is: `DigitalOut24V` is set and read
    back, `DigitalIn24V` read as 0 or 1, `Loop420` read in ampere, `Rtd2Wire`
    read in ohm, `AnalogOut10V` set and read back in volt. A `Loop420`
    channel also reads a three-wire `Sensor420`: its `n`, the input, on the
    sensor's `signal`, and its `p` on the sensor's `supply`.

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
