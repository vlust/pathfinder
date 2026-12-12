"""MIL-DTL-38999 Series III connectors, configured by value: shell style,
insert arrangement, pins or sockets, keying and class.

Everything here is read from the standards, linked as `source` on each
record; nothing is filled in:

- The insert arrangements are MIL-STD-1560C with Change 2, per cavity its
  designation, its contact size and where it sits, in mm from the insert's
  centre, looking at the mating face. The library holds the arrangements
  the examples use; adding one is adding its cavities from the figure.
- The part number, the classes, the shell size codes and the slash sheets
  are MIL-DTL-38999M with Amendment 2 (1.3, table I, table II) and its
  Supplement 1.
- The conductors each contact size takes, and the finished wire diameters
  it seals on, are MIL-DTL-38999M table IV.
- The standard contact of each size is the one MIL-STD-1560C names beside
  the arrangements, SAE-AS39029/58 pins and /56 sockets. A connector with
  P or S in its part number is supplied with them (MIL-DTL-38999M 1.4.2),
  so each cavity brings its contact: a sheet passes the conductor.
- A spare cavity takes its contact and a sealing plug, MS27488N table I.

A connector's military part number is derived from what it is configured
with and is on the bill. Two connectors mate only with the same
arrangement, opposite contacts and the same keying; the mating check says
which of the three failed.
"""
load("@pf/connector.star", "Cavity", "Housing", "Insert", "configured")
load("@pf/specs.star", "Form", "Landing", "Mating", "face_id")
load("@pf/representations.star", "insert_faces")
load("@pf/terminations.star", "Bare", "Crimp")
load("@pf/components.star", "ComponentType", "Pin", "part_with")
load("@pf/generics.star", "BACKSHELL", "CONTACT", "SEALING_PLUG")

_1560 = "https://everyspec.com/MIL-STD/MIL-STD-1500-1599/MIL-STD-1560C_CHG-2_56319/"
_38999 = "https://everyspec.com/MIL-SPECS/MIL-SPECS-MIL-DTL/MIL-DTL-38999M_AMENDMENT-2_57021/"
_SUPPLEMENT = "https://everyspec.com/MIL-SPECS/MIL-SPECS-MIL-DTL/MIL-DTL-38999M_SUPPLEMENT-1_52189/"
_MS27488 = "https://everyspec.com/MS-Specs/MS2/MS27000-MS27999/MS27488N_21110/"

def _figure(n):
    return "%s figure %d" % (_1560, n)

FAMILY = "MIL-DTL-38999-III"

def Arrangement(name, shell, cavities, source):
    """One insert arrangement of MIL-STD-1560: its cavities, each with its
    contact size and position.

    Args:
      name: the arrangement, `11-35`.
      shell: the shell size it is for.
      cavities: its cavities, `Cavity(...)`.
      source: the figure it was read from.

    Examples:

    ```python
    A_9_98 = Arrangement("9-98", shell = 9, source = _figure(1),
        cavities = [Cavity("A", size = "20", x = mm(1.65), y = mm(0.97))])
    ```
    """
    return {"pf": "arrangement", "name": name, "shell": shell, "cavities": cavities, "source": source}

# --- Contacts: the standard contact of each size (MIL-STD-1560C), the
# conductors it takes and the finished wire diameter its grommet seals on
# (MIL-DTL-38999M table IV).
_WIRE = {
    "22D": ([(awg(28), awg(22))], (mm(0.76), mm(1.37))),
    "20": ([(awg(24), awg(20))], (mm(1.02), mm(2.11))),
    "16": ([(awg(20), awg(16))], (mm(1.65), mm(2.77))),
}
_STANDARD = {
    # size: (pin, socket)
    "22D": ("M39029/58-360", "M39029/56-348"),
    "20": ("M39029/58-363", "M39029/56-351"),
    "16": ("M39029/58-364", "M39029/56-352"),
}

def _contact(size, gender):
    pin, socket = _STANDARD[size]
    return Crimp(part_with(CONTACT, standard = "SAE-AS39029", mpn = pin if gender == "male" else socket,
        size = size, gender = gender), gauge = _WIRE[size][0])

def _landing(size, gender):
    return Landing(contact = _contact(size, gender), insulation = _WIRE[size][1],
        source = _38999 + " table IV; contacts " + _1560)

"""The sealing plug of each contact size, MS27488N table I: what fills a
spare cavity, beside its contact."""
SEALING_PLUGS = {
    "22D": ComponentType("d38999.MS27488_22_2", parent = SEALING_PLUG, datasheet = _MS27488,
        part = Part(mpn = "MS27488-22-2", colour = "black", contact_size = "23-22", datasheet = _MS27488)),
    "20": ComponentType("d38999.MS27488_20_2", parent = SEALING_PLUG, datasheet = _MS27488,
        part = Part(mpn = "MS27488-20-2", colour = "red", contact_size = "20", datasheet = _MS27488)),
    "16": ComponentType("d38999.MS27488_16_2", parent = SEALING_PLUG, datasheet = _MS27488,
        part = Part(mpn = "MS27488-16-2", colour = "green", contact_size = "16", datasheet = _MS27488)),
}

# --- Configuration values -------------------------------------------------------

"""A straight plug with removable crimp contacts: MIL-DTL-38999/26."""
PLUG = {"pf": "d38999-style", "slash": "26", "role": "plug", "style": "straight plug"}
"""A jam nut mounting receptacle, removable crimp contacts: /24."""
JAM_NUT = {"pf": "d38999-style", "slash": "24", "role": "receptacle", "style": "jam nut receptacle"}
"""A wall mounting flange receptacle, removable crimp contacts: /20."""
WALL_MOUNT = {"pf": "d38999-style", "slash": "20", "role": "receptacle", "style": "wall mounting receptacle"}
"""A solder mounting hermetic receptacle, solder contacts: /25, as a
device brings it."""
HERMETIC = {"pf": "d38999-style", "slash": "25", "role": "receptacle", "style": "hermetic solder mounting receptacle"}

"""Pin contacts, P."""
PINS = {"pf": "d38999-contacts", "letter": "P", "gender": "male"}
"""Socket contacts, S."""
SOCKETS = {"pf": "d38999-contacts", "letter": "S", "gender": "female"}
"""Pin contacts with an eyelet, hermetic only, X."""
EYELET_PINS = {"pf": "d38999-contacts", "letter": "X", "gender": "male"}

"""The normal polarization, N; series III marks every position."""
KEY_N = {"pf": "d38999-key", "letter": "N"}
"""Alternate polarization A."""
KEY_A = {"pf": "d38999-key", "letter": "A"}
"""Alternate polarization B."""
KEY_B = {"pf": "d38999-key", "letter": "B"}
"""Alternate polarization C."""
KEY_C = {"pf": "d38999-key", "letter": "C"}
"""Alternate polarization D."""
KEY_D = {"pf": "d38999-key", "letter": "D"}

"""Class F: aluminium, electroless nickel, conductive, -65 to +200 °C."""
CLASS_F = {"pf": "d38999-class", "letter": "F", "finish": "electroless nickel", "material": "aluminum"}
"""Class W: aluminium, olive drab cadmium, conductive, -65 to +175 °C."""
CLASS_W = {"pf": "d38999-class", "letter": "W", "finish": "olive drab cadmium", "material": "aluminum"}
"""Class Z: aluminium, zinc-nickel, conductive, -65 to +175 °C."""
CLASS_Z = {"pf": "d38999-class", "letter": "Z", "finish": "zinc-nickel", "material": "aluminum"}
"""Class Y: hermetically sealed, passivated corrosion resistant steel."""
CLASS_Y = {"pf": "d38999-class", "letter": "Y", "finish": "passivated", "material": "corrosion resistant steel"}

# MIL-DTL-38999M table I: the shell size code of the part number.
_SHELL_CODE = {9: "A", 11: "B", 13: "C", 15: "D", 17: "E", 19: "F", 21: "G", 23: "H", 25: "J"}

def Backshell(mpn, shell, screen, datasheet, **values):
    """A backshell for a shell size: a part of the connector, and, where it
    terminates a screen, the `screen` port a sheet passes the screen into.

    Args:
      mpn: its part number.
      shell: the shell size it fits.
      screen: whether it terminates a screen.
      datasheet: its page.
      **values: what else its part states, each an attribute of
        `BACKSHELL`.

    Examples:

    ```python
    M85049_69_09N = Backshell("M85049/69-09N", shell = 9, screen = True,
        datasheet = "https://uk.rs-online.com/web/p/circular-connector-backshells/2067552")
    ```
    """
    return {"pf": "backshell", "mpn": mpn, "shell": shell,
            "screen": Landing(forms = [Form(Bare)], source = datasheet + "; the screen is terminated on the backshell") if screen else None,
            "part": ComponentType("d38999." + mpn.replace("/", "_").replace("-", "_"), parent = BACKSHELL, datasheet = datasheet,
                part = Part(**(values | {"mpn": mpn, "datasheet": datasheet})))}

"""SAE-AS85049/69 straight heat-shrink backshell for shell size 9, aluminium,
electroless nickel, spin coupling, 18.03 mm long, as the distributor's page
states it. The screen is terminated on it and so on the shell. A backshell
for any other shell size is not in this library: no page read so far states
one."""
M85049_69_09N = Backshell("M85049/69-09N", shell = 9, screen = True,
    standard = "SAE-AS85049/69", shell_size = 9, finish = "electroless nickel", length = mm(18.03),
    datasheet = "https://uk.rs-online.com/web/p/circular-connector-backshells/2067552")

def _value(value, kind, what, examples):
    if type(value) != "dict" or value.get("pf") != kind:
        fail("%s is %s; got %s" % (what, examples, type(value)))
    return value

def D38999(name, style, arrangement, contacts, key, cls = CLASS_F, backshell = None, purpose = None, tag = None,
           type_name = None, **given):
    """One MIL-DTL-38999 Series III connector, configured by value. Its
    military part number, D38999/<slash><class><shell><arrangement><contacts>
    <key>, is derived and on the bill; its contacts come with it, one per
    cavity by size, and a spare cavity, `backX = NotConnected()`, takes its
    contact and a sealing plug.

    Args:
      name: the connector's name.
      style: the shell style, `PLUG`, `JAM_NUT`, `WALL_MOUNT` or `HERMETIC`.
      arrangement: the insert arrangement, `A_11_35`; its shell size is the
        connector's.
      contacts: `PINS`, `SOCKETS` or `EYELET_PINS`.
      key: the polarization, `KEY_N` or `KEY_A` to `KEY_D`.
      cls: the class, finish and material, `CLASS_F` by default.
      backshell: its backshell, which must fit its shell size; one that
        terminates a screen gives the connector `shell` and `screen` ports.
      purpose: what this one is for.
      tag: its tag on drawings.
      type_name: the type, for a device that brings this connector as its
        own face.
      **given: per cavity `faceX` and `backX`, and `shell` and `screen`; or
        the face whole, `face = lox`, an instance of the interface its
        mate carries, whose fields are cavities, `A`.

    Examples:

    ```python
    p3 = D38999("P3", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N,
        backshell = M85049_69_09N, face1 = pt101.p, back1 = w3.a1, screen = w3.aS)
    ```
    """
    style = _value(style, "d38999-style", "style", "PLUG, JAM_NUT, WALL_MOUNT or HERMETIC")
    layout = _value(arrangement, "arrangement", "arrangement", "an arrangement such as A_9_35")
    style_of_contacts = _value(contacts, "d38999-contacts", "contacts", "PINS, SOCKETS or EYELET_PINS")
    polarization = _value(key, "d38999-key", "key", "KEY_N or KEY_A to KEY_D")
    finish = _value(cls, "d38999-class", "cls", "a class such as CLASS_F")
    size = layout["shell"]
    if backshell != None:
        _value(backshell, "backshell", "backshell", "a backshell such as M85049_69_09N")
        if backshell["shell"] != size:
            fail("%s: backshell %s fits shell size %d, and arrangement %s is shell size %d" % (
                name, backshell["mpn"], backshell["shell"], layout["name"], size))
    pn = "D38999/%s%s%s%s%s%s" % (style["slash"], finish["letter"], _SHELL_CODE[size],
        layout["name"].split("-")[1], style_of_contacts["letter"], polarization["letter"])
    gender = style_of_contacts["gender"]
    sizes = {c["size"]: True for c in layout["cavities"]}
    insert = Insert(FAMILY, "%s %s" % (layout["name"], "pins" if gender == "male" else "sockets"), gender,
        cavities = layout["cavities"], landing = {s: _landing(s, gender) for s in sizes},
        size = str(size), arrangement = layout["name"], datasheet = layout["source"],
        spare = {s: SEALING_PLUGS[s] for s in sizes})
    housing = Housing(FAMILY, "D38999/%s shell %d" % (style["slash"], size), style["role"], takes = [str(size)],
        style = style["style"], datasheet = _SUPPLEMENT, shell = True,
        screen = backshell["screen"] if backshell != None else None)
    return configured(name, housing, insert, key = polarization["letter"],
        type_name = type_name or "d38999.%s" % pn.replace("D38999/", "D38999_"),
        part = Part(standard = "MIL-DTL-38999 Series III", mpn = pn,
            style = style["style"], shell_size = size, arrangement = layout["name"],
            contacts = "pins" if gender == "male" else "sockets", key = polarization["letter"],
            finish = finish["finish"], datasheet = _38999),
        parts = [{"role": "backshell", "part": backshell["part"]}] if backshell != None else [],
        purpose = purpose, tag = tag, **given)

# --- Insert arrangements, MIL-STD-1560C ----------------------------------------
A_9_35 = Arrangement("9-35", shell = 9, source = _figure(1), cavities = [
    Cavity("1", size = "22D", x = mm(1.14), y = mm(1.98)),
    Cavity("2", size = "22D", x = mm(1.98), y = mm(-1.14)),
    Cavity("3", size = "22D", x = mm(0.0), y = mm(-2.29)),
    Cavity("4", size = "22D", x = mm(-1.98), y = mm(-1.14)),
    Cavity("5", size = "22D", x = mm(-1.14), y = mm(1.98)),
    Cavity("6", size = "22D", x = mm(0.0), y = mm(0.0)),
])
A_9_98 = Arrangement("9-98", shell = 9, source = _figure(1), cavities = [
    Cavity("A", size = "20", x = mm(1.65), y = mm(0.97)),
    Cavity("B", size = "20", x = mm(0.0), y = mm(-1.91)),
    Cavity("C", size = "20", x = mm(-1.65), y = mm(0.97)),
])
A_11_98 = Arrangement("11-98", shell = 11, source = _figure(2), cavities = [
    Cavity("A", size = "20", x = mm(0.0), y = mm(3.3)),
    Cavity("B", size = "20", x = mm(3.3), y = mm(0.0)),
    Cavity("C", size = "20", x = mm(1.65), y = mm(-2.87)),
    Cavity("D", size = "20", x = mm(-1.65), y = mm(-2.87)),
    Cavity("E", size = "20", x = mm(-3.3), y = mm(0.0)),
    Cavity("F", size = "20", x = mm(0.0), y = mm(0.0)),
])
A_13_35 = Arrangement("13-35", shell = 13, source = _figure(3), cavities = [
    Cavity("1", size = "22D", x = mm(1.14), y = mm(5.0)),
    Cavity("2", size = "22D", x = mm(3.2), y = mm(4.01)),
    Cavity("3", size = "22D", x = mm(4.62), y = mm(2.24)),
    Cavity("4", size = "22D", x = mm(5.16), y = mm(0.0)),
    Cavity("5", size = "22D", x = mm(4.62), y = mm(-2.24)),
    Cavity("6", size = "22D", x = mm(3.2), y = mm(-4.01)),
    Cavity("7", size = "22D", x = mm(1.14), y = mm(-5.0)),
    Cavity("8", size = "22D", x = mm(-1.14), y = mm(-5.0)),
    Cavity("9", size = "22D", x = mm(-3.2), y = mm(-4.01)),
    Cavity("10", size = "22D", x = mm(-4.62), y = mm(-2.24)),
    Cavity("11", size = "22D", x = mm(-5.16), y = mm(0.0)),
    Cavity("12", size = "22D", x = mm(-4.62), y = mm(2.24)),
    Cavity("13", size = "22D", x = mm(-3.2), y = mm(4.01)),
    Cavity("14", size = "22D", x = mm(-1.14), y = mm(5.0)),
    Cavity("15", size = "22D", x = mm(1.14), y = mm(2.72)),
    Cavity("16", size = "22D", x = mm(2.97), y = mm(0.66)),
    Cavity("17", size = "22D", x = mm(2.36), y = mm(-1.91)),
    Cavity("18", size = "22D", x = mm(0.0), y = mm(-3.05)),
    Cavity("19", size = "22D", x = mm(-2.36), y = mm(-1.91)),
    Cavity("20", size = "22D", x = mm(-2.97), y = mm(0.66)),
    Cavity("21", size = "22D", x = mm(-1.14), y = mm(2.72)),
    Cavity("22", size = "22D", x = mm(0.0), y = mm(-0.76)),
])
A_13_98 = Arrangement("13-98", shell = 13, source = _figure(3), cavities = [
    Cavity("A", size = "20", x = mm(0.0), y = mm(4.95)),
    Cavity("B", size = "20", x = mm(3.18), y = mm(3.81)),
    Cavity("C", size = "20", x = mm(4.9), y = mm(0.76)),
    Cavity("D", size = "20", x = mm(4.17), y = mm(-2.67)),
    Cavity("E", size = "20", x = mm(0.0), y = mm(-3.43)),
    Cavity("F", size = "20", x = mm(-4.17), y = mm(-2.67)),
    Cavity("G", size = "20", x = mm(-4.9), y = mm(0.76)),
    Cavity("H", size = "20", x = mm(-3.18), y = mm(3.81)),
    Cavity("J", size = "20", x = mm(1.65), y = mm(-0.38)),
    Cavity("K", size = "20", x = mm(-1.65), y = mm(-0.38)),
])
A_15_97 = Arrangement("15-97", shell = 15, source = _figure(4), cavities = [
    Cavity("A", size = "20", x = mm(1.65), y = mm(5.94)),
    Cavity("B", size = "20", x = mm(4.52), y = mm(4.52)),
    Cavity("C", size = "16", x = mm(5.84), y = mm(-0.58)),
    Cavity("D", size = "20", x = mm(4.52), y = mm(-4.52)),
    Cavity("E", size = "20", x = mm(1.65), y = mm(-5.94)),
    Cavity("F", size = "20", x = mm(-2.26), y = mm(-5.97)),
    Cavity("G", size = "16", x = mm(-5.26), y = mm(-2.41)),
    Cavity("H", size = "20", x = mm(-5.94), y = mm(1.65)),
    Cavity("J", size = "20", x = mm(-4.52), y = mm(4.52)),
    Cavity("K", size = "20", x = mm(-1.65), y = mm(5.94)),
    Cavity("L", size = "16", x = mm(-1.19), y = mm(2.06)),
    Cavity("M", size = "16", x = mm(1.19), y = mm(-2.06)),
])

def device_face(style, arrangement, contacts, key, cls = CLASS_F):
    """The D38999 receptacle a device brings as its own face, for the
    device's type: its pins, one per cavity, `face1` to `face6`, and its
    mating record. A device's type adds its signal over them,
    `"loop": Signal(Loop420, p = "face.1", n = "face.2")`, and the connector's
    part number to its part.

    Args:
      style: the shell style the device has, `HERMETIC` or `WALL_MOUNT`.
      arrangement: its insert arrangement.
      contacts: its contacts, `PINS` or `EYELET_PINS`.
      key: its polarization.
      cls: its class.

    Examples:

    ```python
    face = device_face(HERMETIC, A_9_35, EYELET_PINS, KEY_N, cls = CLASS_Y)
    Sensor = ComponentType("x.Sensor", pins = face["pins"], mating = face["mating"])
    ```
    """
    style = _value(style, "d38999-style", "style", "HERMETIC or WALL_MOUNT")
    layout = _value(arrangement, "arrangement", "arrangement", "an arrangement such as A_9_35")
    contact = _value(contacts, "d38999-contacts", "contacts", "PINS or EYELET_PINS")
    polarization = _value(key, "d38999-key", "key", "KEY_N or KEY_A to KEY_D")
    finish = _value(cls, "d38999-class", "cls", "a class such as CLASS_Y")
    cavities = [c["id"] for c in layout["cavities"]]
    opposite = "plug" if style["role"] == "receptacle" else "receptacle"
    pn = "D38999/%s%s%s%s%s%s" % (style["slash"], finish["letter"], _SHELL_CODE[layout["shell"]],
        layout["name"].split("-")[1], contact["letter"], polarization["letter"])
    # The device's shell is on its face too: a plug's backshell carries a
    # screen to it across the mate, and so to the device's body.
    face = ["face." + c for c in cavities] + ["shell"]
    return {
        "pins": {"face" + c: "face." + c for c in cavities} |
                {"shell": Pin("shell", optional = True, doc = "the receptacle's shell, the device's body")},
        "mating": Mating(face = face, family = FAMILY, role = style["role"],
            key = polarization["letter"], shell = "%s shell %d" % (style["style"], layout["shell"]),
            cavities = cavities + ["shell"], mates_with = [face_id(FAMILY, opposite, polarization["letter"])],
            correspondence = {c: c for c in cavities + ["shell"]}, gender = contact["gender"],
            arrangement = layout["name"], source = layout["source"]),
        "connector": pn,
        "representations": insert_faces("d38999.%s" % pn.replace("D38999/", "D38999_"),
            [(c["id"], c["x"], c["y"]) for c in layout["cavities"]], mating_port = "face.",
            source = layout["source"])[:1],
    }
