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

Each rating is an attribute value declared once, below in `RATINGS`, and
every type of `@pf/generics.star` that has it includes it, so a key means the
same, in the same shape, for every maker; `pf library show <type>` lists
what the parts under a type state.

The conditions a record takes beside its values, named alike everywhere:
`standard`, `phases`, `per` ("pole", "input"), `ambient` (`degC(40)`),
`operating` (the range it works over, beside its nominal `voltage`),
`adjustable`, `taps`, `tolerance`, `typical`, `least` (a least current or
voltage to switch), `resistive`, `inrush`, `duration` (`s(1)`), `backup`,
`state`.

A query reads a part's type: `stated(TYPE, key)` its value, `rated(TYPE,
key, ...)` the records of a rating that hold. A key no type above it
declares stops the build at the query, naming the nearest; a value it
declares that the part does not state, open or named in its datasheet's
`unread`, stops it too, naming the part, for a query cannot judge what
is not stated.

A module picks the first type of a series that fits, smallest first, and
says what it needs where none does:

```python
load("@pf/ratings.star", "first_fitting", "rated", "stated", "within")
fits = lambda t: within(current, stated(t, "setting"))
q1 = first_fitting(MS132, fits)
contactors = rated(AF09Z_30_10_30, "utilisation", category = "AC-3", voltage = V(400))
```
"""

load("@pf/components.star", "Attribute", "Range", "Ratings", "Steps", "closest", "declaration", _part_of = "part_of")

def _rating(ty, doc):
    return Attribute(ty, doc = doc)

"""The ratings a part states, by name, each declared once in its shape:
what every type that has a rating takes from here, `@pf/generics.star`."""
RATINGS = {
    "rated_current": _rating(A, "the current it carries continuously, its In: a breaker's, a fuse's, a residual " +
                                "current device's, a terminal's or a connector's"),
    "rated_voltage": _rating(Ratings, "its rated voltage, each with the kind of current and the standard it is " +
                                      "rated to where the source names them"),
    "insulation_voltage": _rating(V, "its rated insulation voltage, Ui"),
    "impulse_voltage": _rating(V, "its rated impulse withstand voltage, Uimp"),
    "thermal_current": _rating(A, "a switching device's conventional thermal current, Ith"),
    "icn": _rating(A, "a miniature breaker's rated short-circuit capacity (IEC 60898-1)"),
    "icu": _rating(Ratings, "its ultimate breaking capacity at each voltage (IEC 60947-2)"),
    "icw": _rating(Ratings, "the short-time withstand current, and how long"),
    "conditional_short_circuit": _rating(Ratings, "the current a switching device withstands behind the protection " +
                                                  "named in each record's backup"),
    "breaking_capacity": _rating(Ratings, "what a fuse breaks, at each voltage"),
    "utilisation": _rating(Ratings, "what a contact switches in each utilisation category (category, \"AC-3\", " +
                                    "\"AC-15\", \"DC-13\", \"AC-51\"), at a voltage, as a current, a power or both"),
    "setting": _rating(Range(A), "an adjustable overload's current, the range it is set in"),
    "settings": _rating(Steps(A), "the currents a selector offers, each a step"),
    "trip_class": _rating(int, "an overload's trip class, 10 or 20"),
    "short_circuit_release": _rating(A, "where the magnetic release trips"),
    "residual_current": _rating(A, "a residual current device's rated residual current, IΔn"),
    "coil": _rating(Ratings, "what a coil is driven with"),
    "coil_pull_in": _rating(Ratings, "what a coil draws as it pulls in"),
    "coil_holding": _rating(Ratings, "what a coil draws holding"),
    "control": _rating(Ratings, "a solid-state device's control input: what it is driven with and draws"),
    "supply": _rating(Ratings, "what a device's own electronics, a lamp or a coil are fed with, and what they " +
                               "draw (current, power): at most, or typical = True where the source gives a typical draw"),
    "input": _rating(Ratings, "what a supply, a transformer, a charger or a drive takes from the line"),
    "output": _rating(Ratings, "what it gives: the nominal voltage, and its range where it is set (adjustable)"),
    "contact_rating": _rating(Ratings, "a contact rated without a utilisation category: a relay's or a " +
                                       "signalling contact's"),
}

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

def _value(part, key, query):
    """What a part's type states of `key`, read for a query: one its tree
    declares, and its part states."""
    if type(part) != "function":
        fail("%s takes a part's type, such as MS132_2_5 or a type of a series; got %s" % (query, type(part)))
    said = declaration(part, query)
    field = said["fields"].get(key)
    if field == None or field["sort"] != "value":
        values = [name for name, one in said["fields"].items() if one["sort"] == "value"]
        near = closest(key, values)
        fail("%s: neither %s nor a type it is under declares %s%s; they declare %s" % (query, said["name"], key,
            (", did you mean %s?" % near) if near != None else "", ", ".join(sorted(values))))
    value = said["part"].get(key)
    if value == None:
        why = said["unread"].get(key)
        fail(("%s: %s states no %s, which %s declares (%s)%s, so a query cannot judge it: read it into " +
              "its library, or choose another part") % (query, said["name"], key, field["declared"], field["doc"],
            ": its datasheet leaves it unread, %s" % why if why != None else ""))
    return value

def stated(part, key):
    """The value a part's type states of `key`, as a query reads it: the
    key is one a type above it declares, and the part states it. A key
    none declares stops the build at the line, naming the nearest; a
    declared value the part leaves open or names in its datasheet's
    `unread` stops it too, naming the part and why.

    Args:
      part: the part's type, `MS132_2_5`.
      key: the value, `setting`, `rated_current`, `curve`.

    Examples:

    ```python
    within(A(1.9), stated(MS132_2_5, "setting"))
    ```
    """
    return _value(part, key, "stated")

def rated(part, key, **conditions):
    """The records of a part's rating `key` that hold under every
    condition given: a quantity is within the record's value or its range,
    `type = "AC"` takes an "AC/DC" record too, and any other condition is
    the same. The key is read as `stated` reads it: one a type above the
    part declares, and the part states.

    Args:
      part: the part's type, `AF09Z_30_10_30`.
      key: the rating, `utilisation`, `icu`, `coil`.
      **conditions: what each record must state: `category = "AC-3"`,
        `voltage = V(400)`, `type = "DC"`.

    Examples:

    ```python
    ac3 = rated(AF09Z_30_10_30, "utilisation", category = "AC-3", voltage = V(400))
    at_least(ac3[0]["current"], A(1.9))
    ```
    """
    value = _value(part, key, "rated")
    if type(value) != "list":
        fail("rated: %s's %s is a value, not records; read it with stated(%s, %r)" % (
            declaration(part)["name"], key, declaration(part)["name"], key))
    return [record for record in value if _holds(record, conditions)]

"""The part record every component of a library type carries, its
ratings among it: what a module reads to pick a type by; `part_of` of
`@pf/components.star`, which this is."""
part_of = _part_of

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
    always wins over the module's, and is checked as its own are; a
    generic given is placed as it is, its part not chosen.

    Args:
      what: the part, as the error names it: `"Q1, the motor protection switch"`.
      given: the type the sheet chose, or None.
      types: the module's own candidates, smallest first: a series a
        library exports, so a part added to it is one more candidate.
      fits: a function of a part's type, True where the part serves; it
        reads the type with `stated` and `rated`.
      need: what serving means, in words: `"a setting range that holds 1.9 A"`.

    Examples:

    ```python
    q1_type = choose("Q1, the motor protection switch", starter, MS132,
        lambda t: within(current, stated(t, "setting")), "a setting range that holds %s A" % current.value)
    ```
    """
    # A generic given is placed as it is: its part is not chosen, so
    # there is nothing to check yet, and the build says it is not chosen.
    if given != None and "mpn" not in part_of(given):
        return given
    if given != None:
        if not fits(given):
            fail("%s: %s was chosen and does not serve: it needs %s" % (what, _named(given), need))
        return given
    chosen = first_fitting(types, fits)
    if chosen == None:
        fail("%s: none of %s serves; it needs %s. Choose one that does and pass it" % (
            what, ", ".join([_named(t) for t in types]), need))
    return chosen

def first_fitting(types, fits):
    """The first of `types` that `fits` says yes to, or None: list them
    smallest first, and the smallest that serves is chosen.

    Args:
      types: library component types, in the order to try them: a series.
      fits: a function of a part's type, `lambda t: ...`.

    Examples:

    ```python
    q1 = first_fitting(MS132, lambda t: within(A(1.9), stated(t, "setting")))
    ```
    """
    for each in types:
        if fits(each):
            return each
    return None
