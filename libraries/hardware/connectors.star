"""A demonstration connector family with stated mating and contact records.

`demo-4` is invented for this repository. Its dimensions, accepted wire sizes,
and insulation range are plausible round numbers, not a product's. What is real
is the shape of the records and what the checks can conclude from them: two
housings mate because these records say so and say how their cavities
correspond, and a wire fits a contact because the contact's accepted sizes and
insulation range say so.

Replace this with a sourced family and its reviewed drawings before anything
here is used to buy or build hardware.
"""
load("@pf/components.star", "ComponentType", "makes", "part_with")
load("@pf/generics.star", "CONNECTOR", "CONTACT")
load("@pf/representations.star", "connector_faces")
load("@pf/specs.star", "Landing", "Mating", "face_id")
load("@pf/terminations.star", "Crimp")

FAMILY = "demo-4"
CAVITIES = ["1", "2", "3", "4"]
_SOURCE = "demonstration record; no product selected"

# The two housings meet cavity for cavity. Written once so neither side can
# drift from the other, but stated on both, because a pairing only one side
# agrees with is not a pairing.
_STRAIGHT = {"1": "1", "2": "2", "3": "3", "4": "4"}

"""The family's crimp contact, for two listed sizes. The housing brings it:
a sheet passes the conductor into the cavity, and the contact goes on the
end and on the housing's bill."""
DEMO_CONTACT = Crimp(part_with(CONTACT, series = FAMILY, spec = "demo-4 crimp contact"),
    gauge = [mm2(0.5), mm2(0.75)])

def _contact(insulation):
    """The crimp end of a cavity: the contact the housing brings, its sizes,
    and the insulation range its barrel closes over."""
    return Landing(contact = DEMO_CONTACT, insulation = insulation, source = _SOURCE)

def demo_housing(role, key = "A", contacts = CAVITIES, missing_contact = None,
                 insulation = (mm(1.3), mm(2.1))):
    """One housing of the family: a contact per cavity, wires landing behind it.

    `face.N` is the mating end of cavity N's contact and `back.N` is its crimp
    end, joined by the contact's own net. Leaving a cavity out of `contacts`
    demonstrates a housing whose contact was never specified.

    Args:
      role: `plug` or `receptacle`.
      key: its keying, `A` or `B`; two housings mate only in one key.
      contacts: the cavities whose contact is installed.
      missing_contact: a cavity whose contact is not specified.
      insulation: the insulation diameters its contacts' barrels close over.

    Examples:

    ```python
    demo_housing("receptacle", key = "B")("X1")
    ```
    """
    opposite = "receptacle" if role == "plug" else "plug"
    # What each installed contact takes is the landing of its crimp end. A
    # cavity whose contact nobody specified still takes a conductor, and
    # states nothing about how it ends there.
    installed = {"back." + cavity: _contact(insulation) if cavity != missing_contact else
                 Landing(source = _SOURCE + "; this cavity's contact is not specified")
                 for cavity in contacts}
    return ComponentType("hardware.Demo4.%s.%s" % (role, key), parent = CONNECTOR,
        pins = {
            "face1": "face.1", "face2": "face.2", "face3": "face.3", "face4": "face.4",
            "back1": "back.1", "back2": "back.2", "back3": "back.3", "back4": "back.4",
        },
        part = Part(key = key),
        # One net per contact, named after its cavity: the mating end and the
        # crimp end. The wire in a cavity is whatever shares a net with the
        # crimp end, so nothing else has to record it.
        nets = [{"name": cavity, "ports": ["face." + cavity, "back." + cavity]} for cavity in CAVITIES],
        representations = connector_faces("hardware.Demo4.%s" % role, CAVITIES, 2,
            source = _SOURCE, mating_port = "face.", wire_port = "back."),
        mating = Mating(
            face = ["face." + cavity for cavity in CAVITIES],
            family = FAMILY, role = role, key = key, cavities = CAVITIES,
            mates_with = [face_id(FAMILY, opposite, key)],
            correspondence = _STRAIGHT,
            source = _SOURCE),
        landing = installed,
        doc = """One %s housing of the demonstration %s family, key %s.

        Cavity N's contact spans pins face.N and back.N. The housing states
        which family and key it mates with and how its cavities correspond;
        two housings with the same contact count and opposite genders are not
        thereby compatible.
        """ % (role, FAMILY, key))

demo_housing = makes(CONNECTOR, demo_housing)

# Cavity 4's contact is deliberately unspecified: a housing can be bought
# before its contacts are chosen, and the checks have to say so.
DemoPlug = demo_housing("plug", missing_contact = "4")
DemoReceptacle = demo_housing("receptacle")
# A housing of the same family in another key. It fits nothing here, which is
# the point: the checks should say so rather than count contacts and agree.
DemoPlugKeyB = demo_housing("plug", key = "B")
