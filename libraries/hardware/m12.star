"""M12 and M8 circular connector faces, IEC 61076-2-101 and -104, as their
makers' pages name them: the size, the coding, the number of pins, male or
female.

A face is what a device, a box or a cordset end brings: one pin per
position, numbered as the standard numbers them, the mating record, and,
where a page read states where each contact stands, the face drawn with
them and the symbol a circuit diagram draws it with. Two faces mate with the
same size and coding and opposite genders; a plug of fewer pins mates a
socket of more, position for position.

Where the contacts stand, looking at the face with its key at the top:

- M12 A-coded, 3 to 5 pins: the male face has 1 at the upper right, 2 at
  the upper left, 3 at the lower left and 4 at the lower right, at 45° on a
  5 mm pitch circle, and 5 at the centre; the face is 12 mm across. A
  3-pin plug has 1, 3 and 4 of them. The female face is its mirror image.
- M8 A-coded, 4 pins: the male face has 2 and 4 at the top, 60° apart, 1
  at the left and 3 at the right, on a pitch circle of about 3.5 mm; the
  female face is its mirror image.

Every other size, coding and count is not drawn: no page read states it.
"""
load("@pf/specs.star", "Mating", "face_id")
load("@pf/representations.star", "circular_face")
load("@pf/symbols.star", "circular_connector")

_C45 = 0.70711
_S60 = 0.86603

# Source: L-com, "M12 Connector Codes Deciphered", white paper, 2024, page 4,
# "A-coded M12 5 pin connector male/female pinout":
# https://www.l-com.com/images/downloadables/white-papers/l-com-m12-codes-white-paper.pdf
# Its pin arrangement gives the pitch circle, Ø 5, the 45° between the
# contacts and the axes, and the face, Ø 12; its male face puts 1 at the upper
# right, 2 upper left, 3 lower left, 4 lower right, 5 at the centre, the key
# between 1 and 2. Its page 3 draws the 3- and 4-pin A-coded faces with the
# same positions. The paper draws its female face the same as its male, which
# could not mate: a socket meets the pins face to face, so it is the male face
# mirrored. Beckhoff draws its M12 sockets so ("M12 sockets of EP2028-0032",
# https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/1143596939.html).
# Positions in mm, x across and y up, on the male face.
_M12_A = {"1": (1.768, 1.768), "2": (-1.768, 1.768), "3": (-1.768, -1.768), "4": (1.768, -1.768), "5": (0.0, 0.0)}

# Source: Beckhoff's EtherCAT Box documentation, Connectors, its M8 plug and
# socket drawings:
# https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/12125453067.html
# The plug has 2 and 4 at the top, 1 at the left and 3 at the right; the
# socket is its mirror. The angles, 60° apart at the top and level at the
# sides, are read off the drawing, and the pitch circle off Beckhoff's photo
# of the EP2028-0032, to about half a millimetre. Neither drawing shows the
# key, so none is drawn.
_M8_A = {"1": (-1.75, 0.0), "2": (-0.875, 1.516), "3": (1.75, 0.0), "4": (0.875, 1.516)}

_DRAWN = {"M12-A": {"contacts": _M12_A, "rim": 12.0, "key": (0, 1), "counts": [3, 4, 5],
                    "source": "L-com, M12 Connector Codes Deciphered, page 4: Ø 5 pitch circle at 45°, Ø 12 face; " +
                              "the female face is the male mirrored, as Beckhoff draws its sockets"},
          "M8-A": {"contacts": _M8_A, "rim": 8.0, "key": None, "counts": [4],
                   "source": "Beckhoff EtherCAT Box documentation, Connectors: the M8 plug and socket drawings; " +
                             "the pitch circle read off Beckhoff's photo of the EP2028-0032"}}

# A turn clockwise, in eighths of a turn: its cosine and sine.
_TURNS = {0: (1.0, 0.0), 45: (_C45, _C45), 90: (0.0, 1.0), 135: (-_C45, _C45),
          180: (-1.0, 0.0), 225: (-_C45, -_C45), 270: (0.0, -1.0), 315: (_C45, -_C45)}

def m12_contacts(coding, positions, gender, size = "M12", only = None, turn = 0):
    """Where each contact of an M12 or M8 face stands, looking at that face.

    Returns `[(designation, x, y)]` in mm from the face's centre, x across
    and y up, or `None` where no page read states the positions.

    Args:
      coding: the coding letter, `A`.
      positions: how many pins.
      gender: `male` or `female`.
      size: `M12` or `M8`.
      only: the pins it has, where it has fewer than the positions.
      turn: how far the face is turned clockwise on its device, in degrees,
        a multiple of 45; the key is at the top at 0.

    Examples:

    ```python
    contacts = m12_contacts("A", 5, "female", turn = 45)
    ```
    """
    drawn = _DRAWN.get("%s-%s" % (size, coding))
    if drawn == None or positions not in drawn["counts"]:
        return None
    if turn not in _TURNS:
        fail("a face is turned by a multiple of 45 degrees; got %r" % (turn,))
    c, s = _TURNS[turn]
    cavities = only if only != None else [str(n + 1) for n in range(positions)]
    placed = []
    for cavity in cavities:
        x, y = drawn["contacts"][cavity]
        # The female face meets the male face to face: its mirror image.
        x = -x if gender == "female" else x
        placed.append((cavity, x * c + y * s, y * c - x * s))
    return placed

def m12_key(size = "M12", coding = "A", turn = 0):
    """The direction of an M12 or M8 face's key from its centre, `(x, y)`
    with y up, or `None` where no page read shows it.

    Args:
      size: `M12` or `M8`.
      coding: the coding letter.
      turn: how far the face is turned clockwise, as `m12_contacts` takes it.

    Examples:

    ```python
    key = m12_key(turn = 45)
    ```
    """
    drawn = _DRAWN.get("%s-%s" % (size, coding))
    if drawn == None or drawn["key"] == None:
        return None
    c, s = _TURNS[turn]
    x, y = drawn["key"]
    return (x * c + y * s, y * c - x * s)

def m12_face(coding, positions, gender, role, size = "M12", prefix = "face.", only = None, parameter = None):
    """One M12 or M8 face: its pins, `face1` to `faceN`, its mating record,
    and, where its positions are known, its drawing and its symbol's face.

    Args:
      coding: the coding letter, `A` for sensors and actuators, `D` for
        Ethernet.
      positions: how many pins.
      gender: `male` (pins) or `female` (sockets).
      role: `receptacle` on a device or a box, `plug` on a cable end.
      size: `M12` or `M8`.
      prefix: what the face's ports are called before their pin number,
        `face.` on a device, `X01.` on a box of several sockets, `a.` and
        `b.` on a cordset's two ends.
      only: the pins it has, where it has fewer than the positions: a
        3-pin plug of an A-coded M12 has 1, 3 and 4.
      parameter: what the pins' parameters are called before their number,
        where it is not the prefix's own name: `x01` for a socket marked `X01.`.

    Examples:

    ```python
    face = m12_face("A", 4, "female", "receptacle")
    ```
    """
    if size not in ["M12", "M8"]:
        fail("a circular sensor connector is M12 or M8; got %r" % (size,))
    if gender not in ["male", "female"] or role not in ["plug", "receptacle"]:
        fail("an M12 face is male or female, a plug or a receptacle")
    family = "IEC 61076-2 %s-%s" % (size, coding)
    cavities = only if only != None else [str(n + 1) for n in range(positions)]
    if parameter == None:
        parameter = prefix.rstrip(".").replace(".", "_") if prefix != "face." else "face"
    opposite = "plug" if role == "receptacle" else "receptacle"
    face = {
        "pins": {parameter + c: prefix + c for c in cavities},
        "mating": Mating(face = [prefix + c for c in cavities], family = family, role = role,
            key = coding, cavities = cavities,
            mates_with = [face_id(family, opposite, coding)],
            correspondence = {c: c for c in cavities}, gender = gender,
            arrangement = "%s %s-coded" % (size, coding),
            source = "IEC 61076-2-101 (M12) and -104 (M8), as the makers' pages name them"),
        "cavities": cavities,
        "prefix": prefix,
    }
    contacts = m12_contacts(coding, positions, gender, size, only)
    if contacts == None:
        return face
    drawn = _DRAWN["%s-%s" % (size, coding)]
    rim = drawn["rim"]
    title = "%s %s-coded, %d-pin %s" % (size, coding, positions, gender)
    return face | {
        "contacts": contacts,
        # The symbol draws the face to scale inside its rim.
        "glyph": ([(x / (rim / 2), y / (rim / 2)) for _, x, y in contacts], gender, drawn["key"]),
        "representations": [circular_face("iec.%s-%s.%d.%s.%s" % (size, coding, positions, gender, prefix.rstrip(".")),
            contacts, gender, rim, key = drawn["key"], prefix = prefix, label = title,
            contact = 0.75 if size == "M12" else 0.45, region = 1.05 if size == "M12" else 0.6,
            source = drawn["source"],
            doc = "The %s face, looking at it, its key at the top: each contact where it stands." % title)],
    }

def m12_symbol(faces, wired = True, side = "left"):
    """How a circuit diagram draws an M12 or M8 part: its face, and its
    contacts' rows beneath it.

    One face is a device's receptacle (`wired = False`) or a moulded plug
    with its cable's cores behind it, `back.1` and on. Two faces are a
    cordset's ends, `a.` at the left and `b.` at the right.

    Args:
      faces: one or two `m12_face` results, each with its positions known.
      wired: whether one face has a wire side, `back.`.
      side: where a face alone is wired, `left` or `right`.

    Examples:

    ```python
    symbol = m12_symbol([m12_face("A", 4, "male", "receptacle")], wired = False)
    ```
    """
    for one in faces:
        if "glyph" not in one:
            fail("no page read states where the contacts of this face stand, so it has no symbol")
    first = faces[0]
    back = faces[1]["prefix"] if len(faces) == 2 else ("back." if wired else None)
    title = "%s.%s" % (first["mating"]["family"].replace("IEC 61076-2 ", "iec."), "-".join(first["cavities"]))
    kind = "cordset" if len(faces) == 2 else ("plug" if wired else "receptacle")
    return circular_connector("%s.%s.%s%s" % (title, "-".join([one["glyph"][1] for one in faces]), kind,
                                             ".right" if side == "right" else ""), first["cavities"],
        [one["glyph"] for one in faces], face = first["prefix"], back = back, side = side,
        doc = "A %s: its face, each contact where it stands, a pin filled and a socket open." % (
            first["mating"]["arrangement"] + " " + kind))
