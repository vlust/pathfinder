"""M12 and M8 circular connector faces, IEC 61076-2-101 and -104, as their
makers' pages name them: the size, the coding, the number of pins, male or
female.

A face is what a device, a box or a cordset end brings: one pin per
position, numbered as the standard numbers them, and the mating record.
Two faces mate with the same size and coding and opposite genders; a plug
of fewer pins mates a socket of more, position for position. No page read states the position coordinates, so the faces are
not drawn.
"""
load("@pf/specs.star", "Mating", "face_id")

def m12_face(coding, positions, gender, role, size = "M12", prefix = "face.", only = None):
    """One M12 or M8 face: its pins, `face1` to `faceN`, and its mating
    record.

    Args:
      coding: the coding letter, `A` for sensors and actuators, `D` for
        Ethernet.
      positions: how many pins.
      gender: `male` (pins) or `female` (sockets).
      role: `receptacle` on a device or a box, `plug` on a cable end.
      size: `M12` or `M8`.
      prefix: what the face's ports are called before their pin number,
        `face.` on a device, `x01.` on a box of several sockets, `a.` and
        `b.` on a cordset's two ends.
      only: the pins it has, where it has fewer than the positions: a
        3-pin plug of an A-coded M12 has 3, 4 and 5.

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
    parameter = prefix.rstrip(".").replace(".", "_") if prefix != "face." else "face"
    opposite = "plug" if role == "receptacle" else "receptacle"
    return {
        "pins": {parameter + c: prefix + c for c in cavities},
        "mating": Mating(face = [prefix + c for c in cavities], family = family, role = role,
            key = coding, cavities = cavities,
            mates_with = [face_id(family, opposite, coding)],
            correspondence = {c: c for c in cavities}, gender = gender,
            arrangement = "%s %s-coded" % (size, coding),
            source = "IEC 61076-2-101 (M12) and -104 (M8), as the makers' pages name them"),
        "cavities": cavities,
    }
