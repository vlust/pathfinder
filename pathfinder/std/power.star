"""Opt-in steady-state DC current budgets. All connected loads run together.

Use physical pin markings in a component's aspects, for example
`aspects = Power(Consumer("+", "-", mA(50)))`. Give the project root a
`PowerStudy()` to trace these loads through supplies, fuses and outputs.
The analysis follows schematic connectivity. It cannot certify protection,
fault clearing, inrush, thermal limits or the installed wiring.
"""

load("@pf/components.star", "Fitted", "part_of")

def _ma(value):
    # A caller selects the applicable record. Never take the first
    # condition of a rating list or infer a maximum from typical data.
    if type(value) == "dict":
        if value.get("type") == "AC" or value.get("current") == None:
            fail("expected a DC current rating")
        value = value["current"]
    if value == None:
        return None
    current = mA.of(value)
    if current < 0:
        fail("current cannot be negative")
    return current

def _limit(value):
    current = _ma(value)
    if not current:
        fail("a current limit must be positive")
    return current

def Power(*facts):
    """The DC facts of a ComponentType, as its namespaced aspects.

    Args:
      *facts: the electrical declarations for this part.

    Examples:

    ```python
    Power(Consumer("+", "-", mA(50)))
    ```
    """
    return {"pf.power": list(facts)}

def Consumer(pin, ret, current = None, typical = False, optional = False):
    """A load from pin to ret. Unknown and estimated draws prevent a pass.
    Use optional for an input that draws nothing while left unwired.

    Args:
      pin: positive input marking.
      ret: return marking.
      current: a current, selected DC rating or None if unknown. A power rating
        must include the operating voltage and yields an estimate.
      typical: the draw is a planning estimate.
      optional: ignore an unwired input.

    Examples:

    ```python
    Consumer("X1", "X2", mA(25))
    ```
    """
    if type(current) == "dict":
        if current.get("type") == "AC":
            fail("Consumer requires a DC rating")
        if "current" not in current and "power" in current and "voltage" in current:
            current = A(W.of(current["power"]) / V.of(current["voltage"]))
            typical = True
        else:
            typical = typical or current.get("typical", False) or current.get("value") == "typical"
    return {"kind": "consumer", "pin": pin, "ret": ret, "ma": _ma(current), "typical": typical, "optional": optional}

def DcSource(pin, ret, limit):
    """The continuous DC output rating between pin and ret.

    Args:
      pin: positive output marking.
      ret: negative output marking.
      limit: available continuous current.

    Examples:

    ```python
    DcSource("+", "-", A(5))
    ```
    """
    return {"kind": "source", "pin": pin, "ret": ret, "limit": _limit(limit)}

def FuseHolder(feed, out):
    """A series path. Fit a catalogue link with the cartridge argument.

    Args:
      feed: supply side marking.
      out: protected side marking.

    Examples:

    ```python
    FuseHolder("1", "2")
    ```
    """
    return {"kind": "fuse", "feed": feed, "out": out}

def Cartridge(link, holder):
    """Fit one fuse to a holder. Its catalogue entry supplies the BOM and rating.

    Args:
      link: catalogue fuse type.
      holder: the host part record, including the size it accepts.

    Examples:

    ```python
    # In a holder's ComponentType declaration
    fittings = {"cartridge": Cartridge}
    f1 = PT_4_HESI("F1", cartridge = SPT_5X20_T4A)
    ```
    """
    part = part_of(link, "cartridge")
    if "fuse" not in part["kinds"] or not part.get("mpn") or not part.get("rated_current"):
        fail("cartridge needs a catalogue fuse with a rated current")
    if not part.get("size") or part["size"] != holder.get("fuse"):
        fail("cartridge %s does not fit %s" % (part["mpn"], holder.get("fuse")))
    return Fitted(part, role = "cartridge")

def FuseLimit(pin, maximum):
    """Require a fuse upstream of a positive feed, with a stated nominal ceiling.
    This checks the current marking only. Fuse class and clearing remain open.

    Args:
      pin: input marking on this component.
      maximum: maximum permitted nominal fuse current.

    Examples:

    ```python
    FuseLimit("Up", A(10))
    ```
    """
    return {"kind": "fuse-limit", "pin": pin, "maximum": _limit(maximum)}

def RequireFuse(at, maximum):
    """Apply a project fuse ceiling to a positive terminal or an individual wire.
    The project supplies the permitted limit for this installation. A smaller
    library limit still applies.

    Args:
      at: a port or conductor on the positive feed.
      maximum: maximum permitted nominal fuse current.

    Examples:

    ```python
    RequireFuse(at = x1.p1, maximum = A(4))
    ```
    """
    if type(at) not in ["port", "parameter", "conductor"]:
        fail("RequireFuse takes a positive terminal or an individual wire")
    aspect("pf.fuse-limits", {"at": at, "maximum": _limit(maximum)}, append = True)

def PowerContact(feed, out, limit):
    """A rated feed through a bridge or a contact assumed closed in this study.

    Args:
      feed: supply side marking.
      out: downstream marking.
      limit: permitted contact current.

    Examples:

    ```python
    PowerContact("Up", "+24 V", A(10))
    ```
    """
    return {"kind": "contact", "feed": feed, "out": out, "limit": _limit(limit)}

def Outputs(feed, ret, pins, each, total = None, at = None):
    """Sourcing outputs on one supply, optionally sharing a sum limit at a stated ambient.

    Args:
      feed: input powering the outputs.
      ret: shared return marking.
      pins: physical output markings.
      each: current limit per output.
      total: optional combined output limit.
      at: ambient for which the combined limit is given.

    Examples:

    ```python
    Outputs("+", "-", ["1", "2"], each = mA(500), total = mA(800))
    ```
    """
    if not pins or len(pins) != len({pin: True for pin in pins}):
        fail("Outputs needs distinct output pins")
    return {"kind": "outputs", "feed": feed, "ret": ret, "pins": pins, "each": _limit(each),
            "total": _limit(total) if total != None else None, "at": degC.of(at) if at != None else None}

def ReturnPath(pin, ret):
    """A current input returning to a common reference through its measurement circuit.

    Args:
      pin: measurement input marking.
      ret: return marking.

    Examples:

    ```python
    ReturnPath("IN1", "0 V")
    ```
    """
    return {"kind": "return", "pin": pin, "ret": ret}

def RailSupply(bus, pin, ret, idle, ratio, limits, max_passive = None):
    """Feed consecutive rail modules. Input draw is idle + ratio times bus current.

    Limits are (minimum ambient, maximum ambient, capacity) bands in order.
    At a shared boundary the earlier band applies.

    Args:
      bus: name shared by the supply and terminals.
      pin: input supplying this bus.
      ret: input return marking.
      idle: input current at zero bus load.
      ratio: input current per ampere of bus load.
      limits: temperature bands and current ratings.
      max_passive: maximum number of consecutive passive terminals.

    Examples:

    ```python
    RailSupply("E-bus", "Us", "0 V", mA(70), 0.25, [(degC(-25), degC(55), A(2))])
    ```
    """
    if not limits or ratio <= 0 or idle == None:
        fail("RailSupply needs idle draw, a positive input ratio and temperature bands")
    if max_passive != None and (type(max_passive) != "int" or max_passive < 0):
        fail("max_passive must be a nonnegative integer")
    return {"kind": "rail-supply", "max_passive": max_passive, "bus": bus, "pin": pin, "ret": ret, "idle": _ma(idle),
            "ratio": ratio, "limits": [[degC.of(lo), degC.of(hi), _limit(ma)] for lo, hi, ma in limits]}

def RailLoad(bus, current = None, typical = False, passive = False):
    """One module on the rail bus. Omit an unknown consumption.

    Args:
      bus: name of the rail bus.
      current: bus current, or None if unknown.
      passive: passes the bus through without participating in data transfer.
      typical: the current is a planning estimate.

    Examples:

    ```python
    RailLoad("E-bus", mA(110), typical = True)
    ```
    """
    if passive and current != None:
        fail("a passive terminal consumes no bus current")
    return {"kind": "rail-load", "bus": bus, "passive": passive,
            "ma": 0 if passive else _ma(current), "typical": typical}

def RailEnd(bus):
    """The end cover of a contiguous block.

    Args:
      bus: name of the rail bus.

    Examples:

    ```python
    RailEnd("E-bus")
    ```
    """
    return {"kind": "rail-end", "bus": bus}

def PowerStudy(ambient = None, reserve = {}):
    """Check all declared DC feeds. Set the design ambient and optional headroom
    per budget in the root, e.g. `reserve = {"source": percent(20)}`.
    Reserve reduces the available current. It cannot increase a rating.

    Args:
      ambient: design temperature used to select conditional ratings.
      reserve: percentages keyed by source, fuse, contact, output, bank or bus.

    Examples:

    ```python
    PowerStudy(ambient = degC(40), reserve = {"source": percent(20)})
    ```
    """
    margins = {}
    for kind, margin in reserve.items():
        value = percent.of(margin)
        if kind not in ["source", "fuse", "contact", "output", "bank", "bus"] or value < 0 or value >= 100:
            fail("expected a power budget and a reserve from 0 to less than 100 percent")
        margins[kind] = value
    aspect("pf.power-study", {"ambient": degC.of(ambient) if ambient != None else None, "reserve": margins})
