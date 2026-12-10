"""Ratings as values: what a part is rated for, and under which conditions,
and the queries a module or a solver picks a part by.

A rating a cabinet picks a part by is a value a query compares, never
prose. Every library writes it in one of three shapes, the same for the
same key:

- a quantity, where the rating holds without a condition:
  `rated_current = A(16)`;
- a range, a `(min, max)` pair in one unit: `setting = (A(0.4), A(0.63))`;
- a list of `Rating` records, where it holds under conditions, even when
  the source gives one: `icu = [AC(current = kA(100), voltage = V(400))]`.

Each value is written in the unit its source writes it in, `kA(10)`,
`kW(5.5)`, `degC(40)`, and recorded so; a query reads it in another unit of
its kind with the unit's `of`, `A.of(kA(10))`, and never changes it.

The keys, the same for every maker:

- `rated_current`, a quantity: the current a breaker, a fuse, a residual
  current device, a terminal or a connector carries continuously, its In.
- `rated_voltage`, records: its rated voltage, each with the kind of
  current and the standard it is rated to where the source names them.
- `insulation_voltage` (Ui) and `impulse_voltage` (Uimp), quantities.
- `thermal_current`, a quantity: a switching device's conventional thermal
  current, Ith.
- `icn`, a quantity: a miniature breaker's rated short-circuit capacity
  (IEC 60898-1). `icu`, records: its ultimate breaking capacity at each
  voltage (IEC 60947-2). `icw`, records: the short-time withstand current
  and how long. `conditional_short_circuit`, records: the current a
  switching device withstands behind the protection named in `backup`.
  `breaking_capacity`, records: a fuse's.
- `utilisation`, records: what a contact switches in each utilisation
  category (`category`, "AC-3", "AC-15", "DC-13", "AC-51"), at a voltage,
  as a current, a power or both. A contactor's, a motor protection
  switch's AC-3 motor power, a switch disconnector's, a relay's or a solid
  state relay's contacts, a control device's contact element.
- `setting`, a range: an adjustable overload's current. `settings`, a
  list of quantities: the steps a selector offers. `trip_class`, an int.
  `short_circuit_release`, a quantity: where the magnetic release trips.
- `residual_current`, a quantity: a residual current device's IΔn.
- `coil`, records: what a coil is driven with; `coil_pull_in` and
  `coil_holding`, records: what it draws. `control`, records: a solid
  state relay's control input, the same.
- `supply`, records: what a device's own electronics, a lamp's or a
  coil's, are fed with, and what they draw (`current`, `power`): at most,
  or `typical = True` where the source gives a typical draw.
- `input`, records: what a power supply, a transformer or a drive takes
  from the line. `output`, records: what it gives; the nominal voltage,
  and its range where it is set (`adjustable`).
- `contact_rating`, records: a contact rated without a utilisation
  category, a relay's or a signalling contact's.

The conditions a record takes beside its values, named alike everywhere:
`standard`, `phases`, `per` ("pole", "input"), `ambient` (`degC(40)`),
`operating` (the range it works over, beside its nominal `voltage`),
`adjustable`, `taps`, `tolerance`, `typical`, `least` (a least current or
voltage to switch), `resistive`, `inrush`, `duration` (`s(1)`), `backup`,
`state`.

A module picks the first type of a list that fits, smallest first, and
says what it needs where none does:

```python
load("@pf/ratings.star", "first_fitting", "part_of", "rated", "within")
fits = lambda part: within(current, part["setting"])
q1 = first_fitting([MS132_1_6, MS132_2_5, MS132_4_0], fits)
contactors = rated(part_of(AF09Z_30_10_30), "utilisation", category = "AC-3", voltage = V(400))
```
"""

# The quantities a record states beside its conditions, each by its kind.
_QUANTITIES = {
    "current": A,
    "voltage": V,
    "power": W,
    "apparent_power": VA,
    "frequency": Hz,
}

_TYPES = ["AC", "DC", "AC/DC"]

# Each kind's unit, by every symbol of that kind: what a comparison reads
# both sides in.
_BASE = {symbol: unit for unit in [A, V, W, VA, Hz, s, degC, Nm, A2s, mm, mm2, ohm, bar, percent]
         for symbol in unit.units}

def _quantity(value):
    return type(value) == "struct" and hasattr(value, "unit") and hasattr(value, "value")

def _unit(field, value, kind):
    """`value` is a quantity of `kind`, or a (min, max) pair of them."""
    if type(value) == "tuple":
        if len(value) != 2:
            fail("Rating: %s takes a quantity or a (min, max) pair, got %d values" % (field, len(value)))
        for end in value:
            _unit(field, end, kind)
        if value[0].unit != value[1].unit:
            fail("Rating: %s's range is in two units, %s and %s; write both ends in one" % (field, value[0].unit, value[1].unit))
        if value[0].value > value[1].value:
            fail("Rating: %s's range runs from %s to %s, the larger first" % (field, value[0].value, value[1].value))
        return
    if not _quantity(value):
        fail("Rating: %s takes a quantity, such as %s(1), got %s" % (field, kind.unit, repr(value)))
    if value.unit not in kind.units:
        fail("Rating: %s takes a %s, %s; got %s %s" % (field, kind.kind, " or ".join(kind.units), value.value, value.unit))

def Rating(type = None, category = None, current = None, voltage = None, power = None, apparent_power = None,
           frequency = None, **conditions):
    """A rating with its conditions: one record of a rating's list.

    Args:
      type: the kind of current, "AC", "DC" or "AC/DC"; `AC(...)` and
        `DC(...)` say it shorter.
      category: the utilisation category, as IEC 60947 writes it: "AC-3",
        "AC-15", "DC-13", "AC-51".
      current: the rated current, or a (min, max) pair.
      voltage: the voltage it holds at, or a (min, max) pair.
      power: the rated power, `kW(5.5)`.
      apparent_power: the rated apparent power, `VA(63)`.
      frequency: the frequency, or a (min, max) pair.
      **conditions: any other condition, as a value where `@pf` has its
        unit and else in the source's words: `per = "pole"`, `ambient =
        degC(40)`, `duration = s(1)`, `phases = 3`, `standard = "IEC
        60898-1"`, `backup = "gG 25 A"`.

    Examples:

    ```python
    icu = [AC(current = kA(10), voltage = V(230)), DC(current = kA(10), voltage = V(60))]
    utilisation = [AC(category = "AC-3", voltage = V(400), current = A(9), power = kW(4))]
    ```
    """
    if type != None and type not in _TYPES:
        fail("Rating: type is one of %s, got %s" % (", ".join(_TYPES), repr(type)))
    record = {}
    if type != None:
        record["type"] = type
    if category != None:
        record["category"] = category
    for field, value in [("current", current), ("voltage", voltage), ("power", power),
                         ("apparent_power", apparent_power), ("frequency", frequency)]:
        if value != None:
            _unit(field, value, _QUANTITIES[field])
            record[field] = value
    if not record and not conditions:
        fail("Rating: a rating states at least one value")
    return record | conditions

def AC(**fields):
    """A rating on alternating current: `Rating(type = "AC", ...)`.

    Args:
      **fields: what `Rating` takes beside its type.

    Examples:

    ```python
    icu = [AC(current = kA(10), voltage = V(400))]
    ```
    """
    return Rating(type = "AC", **fields)

def DC(**fields):
    """A rating on direct current: `Rating(type = "DC", ...)`.

    Args:
      **fields: what `Rating` takes beside its type.

    Examples:

    ```python
    coil = [DC(voltage = V(24))]
    ```
    """
    return Rating(type = "DC", **fields)

def ACDC(**fields):
    """A rating that holds on either: `Rating(type = "AC/DC", ...)`.

    Args:
      **fields: what `Rating` takes beside its type.

    Examples:

    ```python
    contact_rating = [ACDC(current = A(6), voltage = V(250))]
    ```
    """
    return Rating(type = "AC/DC", **fields)

def _number(value, unit):
    if not _quantity(value):
        fail("a rating compares quantities, such as A(1); got %s" % repr(value))
    return unit.of(value)

def _base(value):
    if not _quantity(value) or value.unit not in _BASE:
        fail("a rating compares quantities, such as A(1); got %s" % repr(value))
    return _BASE[value.unit]

def _pair(rating):
    """Whether a rating is a (min, max) pair: a part keeps one as a list."""
    return type(rating) in ["tuple", "list"] and len(rating) == 2

def within(value, rating):
    """Whether a quantity is within a rating: between the ends of a `(min,
    max)` pair, or the same as a single quantity, in whatever units of
    one kind each is written.

    Args:
      value: the quantity, `A(1.9)`.
      rating: a quantity, or a `(min, max)` pair.

    Examples:

    ```python
    within(A(1.9), (A(1.6), A(2.5)))   # True
    within(V(400), V(400))             # True
    ```
    """
    unit = _base(value)
    if _pair(rating):
        return _number(rating[0], unit) <= unit.of(value) and unit.of(value) <= _number(rating[1], unit)
    return _number(rating, unit) == unit.of(value)

def at_least(value, least):
    """Whether a quantity is at least another of its kind: a rating's
    largest end where it is a `(min, max)` pair.

    Args:
      value: the rating, a quantity or a `(min, max)` pair.
      least: the least it must be, a quantity.

    Examples:

    ```python
    at_least(kA(10), A(6000))   # True
    ```
    """
    unit = _base(least)
    top = value[1] if _pair(value) else value
    return _number(top, unit) >= unit.of(least)

def _holds(record, conditions):
    for key, wanted in conditions.items():
        stated = record.get(key)
        if stated == None:
            return False
        if key == "type":
            if stated != wanted and stated != "AC/DC":
                return False
        elif _quantity(wanted):
            if not within(wanted, stated):
                return False
        elif stated != wanted:
            return False
    return True

def rated(part, key, **conditions):
    """The records of a part's rating `key` that hold under every
    condition given: a quantity is within the record's value or its range,
    `type = "AC"` takes an "AC/DC" record too, and any other condition is
    the same. A part that states no such rating has none.

    Args:
      part: the part, as `part_of(TYPE)` reads it.
      key: the rating, `utilisation`, `icu`, `coil`.
      **conditions: what each record must state: `category = "AC-3"`,
        `voltage = V(400)`, `type = "DC"`.

    Examples:

    ```python
    ac3 = rated(part_of(AF09Z_30_10_30), "utilisation", category = "AC-3", voltage = V(400))
    at_least(ac3[0]["current"], A(1.9))
    ```
    """
    stated = part.get(key)
    if stated == None:
        return []
    if type(stated) != "list":
        fail("%s's %s is a quantity, not records; read it as part[%s]" % (part.get("designation", part.get("mpn", "the part")), key, repr(key)))
    return [record for record in stated if _holds(record, conditions)]

def part_of(component_type):
    """The part record every component of a library type carries, its
    ratings among it: what a module reads to pick a type by.

    Args:
      component_type: a library's component type, `MS132_2_5`.

    Examples:

    ```python
    part_of(MS132_2_5)["setting"]   # (A(1.6), A(2.5))
    ```
    """
    if type(component_type) != "function":
        fail("part_of takes a library's component type, such as MS132_2_5; got %s" % type(component_type))
    described = component_type(None, describe = True)
    part = described.get("aspects", {}).get("part")
    if part == None:
        fail("%s carries no part: nothing is bought by it" % described.get("name", "the type"))
    return part

def shown(value):
    """A quantity, a range or a rating in words, as an error or a purpose
    names it: `1.9 A`, `1.6 to 2.5 A`, `24 V DC`.

    Args:
      value: a quantity, a (min, max) pair of them, or a rating record.

    Examples:

    ```python
    fail("K1 needs a coil for " + shown(DC(voltage = V(24))))
    ```
    """
    if type(value) == "dict":
        words = [shown(value[k]) for k in ["current", "voltage", "power", "apparent_power", "frequency"] if k in value]
        return " ".join(words + [value[k] for k in ["type", "category"] if k in value])
    if type(value) in ["tuple", "list"] and len(value) == 2:
        return "%s to %s %s" % (value[0].value, value[1].value, value[1].unit)
    return "%s %s" % (value.value, value.unit)

def _named(component_type):
    described = component_type(None, describe = True)
    return described.get("aspects", {}).get("part", {}).get("designation") or described.get("name", "the type")

def choose(what, given, types, fits, need):
    """The type a module makes for one of its parts: `given`, the sheet's
    choice, where it fits, else the first of `types` that fits; where none
    does, the build stops and says what the part needs. A described choice
    always wins over the module's, and is checked as its own are.

    Args:
      what: the part, as the error names it: `"Q1, the motor protection switch"`.
      given: the type the sheet chose, or None.
      types: the module's own candidates, smallest first.
      fits: a function of a part record, True where the part serves.
      need: what serving means, in words: `"a setting range that holds 1.9 A"`.

    Examples:

    ```python
    q1_type = choose("Q1, the motor protection switch", starter, [MS132_1_6, MS132_2_5],
        lambda part: within(current, part["setting"]), "a setting range that holds %s A" % current.value)
    ```
    """
    if given != None:
        if not fits(part_of(given)):
            fail("%s: %s was chosen and does not serve: it needs %s" % (what, _named(given), need))
        return given
    chosen = first_fitting(types, fits)
    if chosen == None:
        fail("%s: none of %s serves; it needs %s. Choose one that does and pass it" % (
            what, ", ".join([_named(t) for t in types]), need))
    return chosen

def first_fitting(types, fits):
    """The first of `types` whose part `fits` says yes to, or None: list
    them smallest first, and the smallest that serves is chosen.

    Args:
      types: library component types, in the order to try them.
      fits: a function of a part record, `lambda part: ...`.

    Examples:

    ```python
    q1 = first_fitting([MS132_1_6, MS132_2_5], lambda part: within(A(1.9), part["setting"]))
    ```
    """
    for each in types:
        if fits(part_of(each)):
            return each
    return None
