"""Project-designed mechanical parts, generic, each sized by its values: a
pedestal, a link, a pivot and a payload. A machine's own pedestal and links
are made with these, as a tank is made with `tank_type`; nothing here is
bought, so nothing here has a datasheet.

How a body states its geometry: a pedestal's or a link's type names its
mounts and puts each at local coordinates in millimetres, `{"j1": (mm(0),
mm(0)), "j2": (mm(2000), mm(0))}`: x along the body, y across it, angles
counter-clockwise. A pedestal's coordinates are where its mounts are in the
world (y up, gravity down). A link's are in its own frame, whose origin and
orientation are the sheet's choice; its pose is derived, never stated (see
`pf-sim`'s mechanism module): from the angle each pivot is drawn at
(`Pivot(..., angle = deg(30))`) or the stroke a run starts a cylinder at.
A body has at most five mounts, the frames of `PF.Mechanical.Link`.

What is stated per instance: a link's mass, inertia and centre of mass, a
payload's mass, a pivot's angle and friction. Every number of these is the
designer's: a link's mass and inertia come from its drawing, which this
library does not have, so an example states them and says where from.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Mount")
load("@pf/sim.star", "Behaviour", "Model", "attribute")
load("@pf/symbols.star", "Payload", "Pivot")

_FRAMES = ["a", "b", "c", "d", "e"]

def _frames(type_name, mounts):
    """Each mount of a body as (name, frame, x, y): the PF frame it is bound
    to, in the order given, and its local coordinates."""
    if type(mounts) != "dict" or not mounts or len(mounts) > len(_FRAMES):
        fail("%s: mounts names one to five mounts, each at (mm(x), mm(y))" % type_name)
    out = []
    for i, (name, at) in enumerate(mounts.items()):
        if type(at) not in ["tuple", "list"] or len(at) != 2 or not all([
            hasattr(v, "unit") and v.unit == "mm" for v in at]):
            fail("%s: mount %s is at (mm(x), mm(y)); got %r" % (type_name, name, at))
        out.append((name, _FRAMES[i], at[0], at[1]))
    return out

def _mounts(frames, doc):
    return {name: Mount(name, doc = doc % (x.value, y.value)) for name, _, x, y in frames}

def pedestal_type(type_name, mounts, doc = None):
    """A body fixed to the ground: its mounts where they are in the world.

    Args:
      type_name: the type's name, `arm.Pedestal`.
      mounts: each mount's name to its place, `(mm(x), mm(y))`, x right and
        y up from the ground point the sheet chooses.
      doc: what it is.

    Returns:
      A component type with those mounts and the model of `PF.Mechanical.Fixed`.

    Examples:

    ```python
    Pedestal = pedestal_type("arm.Pedestal", {"j1": (mm(0), mm(1200)), "c1": (mm(350), mm(400))})
    base = Pedestal("BASE", j1 = j1)
    ```
    """
    frames = _frames(type_name, mounts)
    params = {}
    for _, frame, x, y in frames:
        params[frame + "_x"] = x
        params[frame + "_y"] = y
    return ComponentType(type_name,
        mounts = _mounts(frames, "at x %s mm, y %s mm in the world"),
        part = {"kind": "pedestal"},
        model = Model(mechanical = Behaviour("PF.Mechanical.Fixed",
            ports = {frame: name for name, frame, _, _ in frames}, params = params)),
        doc = doc or "A pedestal: a body bolted to the ground, its mounts at fixed places.")

def link_type(type_name, mounts, doc = None):
    """A rigid body between joints: its mounts at local coordinates, its mass,
    inertia and centre of mass the instance's.

    Args:
      type_name: the type's name, `arm.Boom`.
      mounts: each mount's name to its place on the body, `(mm(x), mm(y))`
        in the body's own frame.
      doc: what it is.

    Returns:
      A component type with those mounts, attributes `mass` (kg),
      `inertia` (kg m² about the centre of mass) and `cm_x`, `cm_y` (the
      centre of mass, mm, local), and the model of `PF.Mechanical.Link`.

    Examples:

    ```python
    Boom = link_type("arm.Boom", {"j1": (mm(0), mm(0)), "j2": (mm(2000), mm(0))})
    boom = Boom("BOOM", j1 = j1_boom, j2 = j2_boom, mass = 60.0, inertia = 20.0, cm_x = mm(1000))
    ```
    """
    frames = _frames(type_name, mounts)
    params = {"m": attribute("mass"), "J": attribute("inertia"),
              "cm_x": attribute("cm_x"), "cm_y": attribute("cm_y")}
    for frame in _FRAMES:
        params[frame + "_x"] = 0
        params[frame + "_y"] = 0
    for _, frame, x, y in frames:
        params[frame + "_x"] = x
        params[frame + "_y"] = y
    return ComponentType(type_name,
        mounts = _mounts(frames, "at x %s mm, y %s mm on the body"),
        attributes = {
            "mass": Attribute(float, required = True, doc = "mass, kg"),
            "inertia": Attribute(float, required = True, doc = "moment of inertia about the centre of mass, kg m²"),
            "cm_x": Attribute(mm, required = True, doc = "centre of mass along the body, local x"),
            "cm_y": Attribute(mm, default = mm(0), doc = "centre of mass across the body, local y"),
        },
        part = {"kind": "link"},
        model = Model(mechanical = Behaviour("PF.Mechanical.Link",
            ports = {frame: name for name, frame, _, _ in frames}, params = params,
            show = {"angle": "phi", "speed": "w"})),
        doc = doc or "A link: a rigid body between joints, its mounts at places on it.")

"""A pin joint: mount `a` on one body's fixing and `b` on the other's; b
turns against a. `angle` is the angle the sheet draws it at, b's frame from
a's, counter-clockwise: the pose the mechanism starts in unless a run says
otherwise. Its friction is viscous, `damping` in N m s/rad, assumed unless
the instance says where it is from."""
_Pivot = Pivot
_Payload = Payload
Pivot = ComponentType("mechanics.Pivot",
    mounts = {"a": Mount("a", doc = "the first body's side"), "b": Mount("b", doc = "the second body's side, turned by angle")},
    attributes = {
        "angle": Attribute(deg, doc = "the angle the sheet draws it at: b's frame from a's"),
        "damping": Attribute(float, default = 20.0, doc = "viscous friction, N m s/rad (assumed by default)"),
    },
    part = {"kind": "pivot"},
    symbol = {"mechanical": _Pivot},
    model = Model(mechanical = Behaviour("PF.Mechanical.Pivot", ports = {"a": "a", "b": "b"},
        params = {"d": attribute("damping")}, start = {"angle": attribute("angle")},
        show = {"angle": "angle", "speed": "w"})),
    doc = """A pin joint between two bodies: one point, free to turn, against bearing friction.

    It positions nothing of its own: it shares its point between its two
    sides, so it needs a body on at least one. Its pin, bushings and grease
    are what it is in a bill; what it is in a simulation is the joint.
    """)

"""A point mass on a mount: the load at a tip, a tool."""
Payload = ComponentType("mechanics.Payload",
    mounts = {"eye": Mount("eye", doc = "where it hangs")},
    attributes = {
        "mass": Attribute(float, required = True, doc = "mass, kg"),
        "inertia": Attribute(float, default = 1.0, doc = "moment of inertia about its point, kg m² (assumed by default)"),
    },
    part = {"kind": "payload"},
    symbol = {"mechanical": _Payload},
    model = Model(mechanical = Behaviour("PF.Mechanical.Payload", ports = {"frame": "eye"},
        params = {"m": attribute("mass"), "J": attribute("inertia")})),
    doc = "A load: a point mass hung on a mount, with a small inertia of its own.")
