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
load("@pf/components.star", "ComponentType", "Pin", "Contact")
load("@pf/representations.star", "connector_faces")
load("@pf/specs.star", "ContactSpec", "MatingInterface", "interface_id")

FAMILY = "demo-4"
CAVITIES = ["1", "2", "3", "4"]
_SOURCE = "demonstration record; no product selected"

# The two housings meet cavity for cavity. Written once so neither side can
# drift from the other, but stated on both, because a pairing only one side
# agrees with is not a pairing.
_STRAIGHT = {"1": "1", "2": "2", "3": "3", "4": "4"}

def _contact(role, insulation):
    return ContactSpec(role = role, termination = "crimp",
        accepts = [mm2(0.5), mm2(0.75)], insulation = insulation, source = _SOURCE)

def demo_housing(role, key = "A", contacts = CAVITIES, missing_contact = None,
                 insulation = (mm(1.3), mm(2.1))):
    """One housing of the family: a contact per cavity, wires landing behind it.

    `face.N` is the mating end of cavity N's contact and `back.N` is its crimp
    end, joined by one contact segment. Leaving a cavity out of `contacts`
    demonstrates a housing whose contact was never specified.
    """
    opposite = "receptacle" if role == "plug" else "plug"
    installed = {cavity: _contact("pin" if role == "plug" else "socket", insulation)
                 for cavity in contacts if cavity != missing_contact}
    return ComponentType("hardware.Demo4.%s.%s" % (role, key),
        pins = {
            "face1": Pin("face.1", Net), "face2": Pin("face.2", Net), "face3": Pin("face.3", Net), "face4": Pin("face.4", Net),
            "back1": Pin("back.1", Net), "back2": Pin("back.2", Net), "back3": Pin("back.3", Net), "back4": Pin("back.4", Net),
        },
        part = Part(kind = "demo-4-" + role, key = key),
        links = [
            Contact("face.1", "back.1", kind = "contact"),
            Contact("face.2", "back.2", kind = "contact"),
            Contact("face.3", "back.3", kind = "contact"),
            Contact("face.4", "back.4", kind = "contact"),
        ],
        representations = connector_faces("hardware.Demo4.%s" % role, CAVITIES, 2,
            source = _SOURCE, mating_port = "face.", wire_port = "back."),
        mating = MatingInterface(
            family = FAMILY, role = role, key = key, cavities = CAVITIES,
            mates_with = [interface_id(FAMILY, opposite, key)],
            correspondence = _STRAIGHT,
            contacts = installed,
            # The wire is crimped into the back of the contact, never into the
            # mating end. Which port that is has to be recorded, not guessed.
            terminations = {cavity: "back." + cavity for cavity in installed},
            source = _SOURCE),
        doc = """One %s housing of the demonstration %s family, key %s.

        Cavity N's contact spans pins face.N and back.N. The housing states
        which family and key it mates with and how its cavities correspond;
        two housings with the same contact count and opposite genders are not
        thereby compatible.
        """ % (role, FAMILY, key))

# Cavity 4's contact is deliberately unspecified: a housing can be bought
# before its contacts are chosen, and the checks have to say so.
DemoPlug = demo_housing("plug", missing_contact = "4")
DemoReceptacle = demo_housing("receptacle")
# A housing of the same family in another key. It fits nothing here, which is
# the point: the checks should say so rather than count contacts and agree.
DemoPlugKeyB = demo_housing("plug", key = "B")
