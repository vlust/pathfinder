"""Physical cable definitions: cores, twist groups, screens, and drain wires.

Pairs describe construction, never electrical continuity. Shield and drain
segments are real conductors with separately connectable ends.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Pin", "Conductor", "Screen", "Contact")
load("@pf/colours.star", _colour = "colour")

def Core(colour, gauge, insulation = None):
    # A core states a code the viewer can actually paint, so an unreadable
    # colour is an authoring error rather than a grey line nobody can explain.
    checked = _colour(colour)
    if not hasattr(gauge, "unit") or gauge.unit not in ["mm2", "AWG"] or gauge.value < 0 or (gauge.unit == "mm2" and gauge.value == 0):
        fail("core gauge must be positive mm2 or a valid AWG size")
    # Insulation diameter is a separate limit from conductor size: a contact
    # can accept the gauge and still not close over the insulation. It stays
    # absent unless a datasheet supplies it.
    if insulation != None and (not hasattr(insulation, "unit") or insulation.unit != "mm" or insulation.value <= 0):
        fail("core insulation diameter must be a positive mm value")
    return {"colour": checked, "gauge": gauge} | ({"insulation": insulation} if insulation != None else {})

def CableType(type_name, cores, pairs = {}, shields = {}, jacket = "", part = {}, datasheet = None, doc = None, pin_names = {}):
    if not cores:
        fail("a cable needs at least one core")
    pair_for = {}
    for pair, members in pairs.items():
        if len(members) != 2 or members[0] == members[1]:
            fail("twisted pairs must contain two distinct cores")
        for core in members:
            if core not in cores or core in pair_for:
                fail("unknown or multiply paired core: " + core)
            pair_for[core] = pair
    all_ids = list(cores)
    for screen, spec in shields.items():
        if any([key not in ["cores", "layers", "drain", "drain_gauge"] for key in spec]):
            fail("undeclared shield construction attribute")
        if screen in all_ids:
            fail("duplicate cable conductor: " + screen)
        all_ids.append(screen)
        if not spec.get("cores") or not all([core in cores for core in spec["cores"]]):
            fail("shield must identify the cores it encloses")
        if not spec.get("layers") or not all([layer in ["foil", "braid"] for layer in spec["layers"]]):
            fail("shield layers must be foil or braid")
        drain = spec.get("drain")
        if drain != None:
            if drain in all_ids:
                fail("duplicate cable conductor: " + drain)
            all_ids.append(drain)
            Core("SN", spec.get("drain_gauge"))
    if not all([type(pin) == "string" and pin and not any([c in pin for c in ["/", ":", ".", "#"]]) for pin in all_ids]):
        fail("cable conductor IDs must be simple nonempty strings")
    links = []
    for core, spec in cores.items():
        checked = Core(spec["colour"], spec["gauge"])
        links.append(Conductor("A." + core, "B." + core, kind = "core", attributes = {"length": "length"},
            fixed = {"core": core, "colour": checked["colour"], "gauge": spec["gauge"]} |
            ({"insulation": spec["insulation"]} if "insulation" in spec else {}) |
            ({"pair": pair_for[core]} if core in pair_for else {})))
    for screen, spec in shields.items():
        links.append(Screen("A." + screen, "B." + screen, attributes = {"length": "length"},
            fixed = {"shield": screen, "layers": spec["layers"], "cores": spec["cores"]}))
        drain = spec.get("drain")
        if drain != None:
            links.append(Conductor("A." + drain, "B." + drain, kind = "drain", attributes = {"length": "length"},
                fixed = {"core": drain, "shield": screen, "gauge": spec["drain_gauge"]}))
            links.append(Contact("A." + screen, "A." + drain, kind = "shield-bond"))
    physical_pins = [end + "." + pin for end in ["A", "B"] for pin in all_ids]
    names = dict(pin_names)
    if any([physical not in physical_pins for physical in names.values()]):
        fail("cable pin_names refers to an unknown physical pin")
    if len(names.values()) != len({physical: True for physical in names.values()}):
        fail("cable pin_names assigns a physical pin more than once")
    # Leave unaliased markings available through the physical pins dictionary.
    if any([parameter in physical_pins for parameter in names]):
        fail("cable pin_names must not shadow physical markings")
    declared = {physical: Net for physical in physical_pins if physical not in names.values()} | {
        parameter: Pin(physical, Net) for parameter, physical in names.items()}
    Constructor = ComponentType(type_name, pins = declared,
        attributes = {"length": Attribute(mm, required = True)},
        part = {"kind": "cable", "spec": {"cores": cores, "pairs": pairs, "shields": shields, "jacket": jacket}} | part,
        datasheet = datasheet, doc = doc, links = links)
    def instantiate(name, pins = {}, length = None, tag = None, **connections):
        if length == None or not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        return Constructor(name, pins = pins, length = length, tag = tag, **connections)
    return instantiate
