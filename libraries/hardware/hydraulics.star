"""Project-designed hydraulic parts, generic, sized by their values: an
oil reservoir, and a manifold block that joins lines. Nothing here is
bought, so nothing here has a datasheet; a machine's own reservoir and
manifold are made with these, as a tank is made with `tank_type`.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Port")
load("@pf/sim.star", "Behaviour", "Model", "attribute", "from_medium")
load("@pf/symbols.star", "Reservoir")

def reservoir_type(type_name, medium, doc = None):
    """An atmospheric oil reservoir: the supply that states its line's
    medium, its oil volume a state, its outlets at the head of the oil.

    Args:
      type_name: the type's name, `hpu.Reservoir`.
      medium: the `Medium(...)` it holds, `HLP46`.
      doc: what it is.

    Returns:
      A component type with ports `suction`, `return` and `drain`, and
      attributes `volume_l` (its volume), `fill_l` (the oil in it at the
      start) and `surface` (the oil's surface, m²).

    Examples:

    ```python
    Tank = reservoir_type("hpu.Reservoir", HLP46)
    tk = Tank("TK-1", suction = suction, ret = ret, volume_l = 60, fill_l = 45, surface = 0.2)
    ```
    """
    return ComponentType(type_name,
        ports = {"suction": Port("suction", doc = "the pump's suction, below the oil"),
                 "ret": Port("return", doc = "the return line, below the oil"),
                 "drain": Port("drain", optional = True, doc = "a leak or drain line")},
        attributes = {
            "volume_l": Attribute(int, required = True, doc = "the reservoir's volume, litres"),
            "fill_l": Attribute(int, required = True, doc = "the oil in it at the start, litres"),
            "surface": Attribute(float, required = True, doc = "the oil's surface, its footprint inside, m²"),
        },
        part = {"kind": "reservoir"}, part_attributes = {"volume_l": "volume_l"},
        symbol = {"fluidic": Reservoir},
        model = Model(fluidic = Behaviour("PF.Fluid.Reservoir",
            ports = {"suction": "suction", "ret": "return", "drain": "drain"},
            params = {"V": attribute("volume_l", scale = 0.001), "V0": attribute("fill_l", scale = 0.001),
                      "area": attribute("surface"), "rho": from_medium("rho")},
            show = {"level": "level", "pressure": "p"}),
            medium = medium),
        doc = doc or """An oil reservoir open to the atmosphere through its breather.

        Its outlets are at the head of the oil above them; the oil's
        volume is what it integrates. It is the pressure boundary of its
        line and states the medium every part on the line reads.
        """)

"""A manifold block: one gallery its ports open into, drawn as the lines
meeting. Its passages are short against the lines on it, so it is the
junction its own net states, as a tee is."""
Manifold4 = ComponentType("hydraulics.Manifold4",
    ports = {"p1": "1", "p2": "2", "p3": "3", "p4": Port("4", optional = True)},
    nets = [["1", "2", "3", "4"]],
    part = {"kind": "manifold"},
    doc = "A manifold gallery with four ports, one volume: what is on one port sees the others.")
