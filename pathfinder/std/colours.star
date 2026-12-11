"""Conductor colour codes and named core colour schemes.

Two responsibilities live here and must not be confused. A *code* names one
conductor's insulation: a base colour and the stripes printed over it. A
*scheme* names an order: which core of a multi-core cable carries which code.

A code is not a scheme, and neither is a port assignment. Where a manufacturer states
its own construction, that construction wins over any scheme here.
"""

"""The codes a colour may be written with, and the plain name for each.

The viewer paints exactly this set; anything else is a code nobody can
honestly draw, so it is rejected at the source rather than guessed at.
"""
COLOUR_NAMES = {
    "BK": "black",
    "BN": "brown",
    "RD": "red",
    "OG": "orange",
    "YE": "yellow",
    "GN": "green",
    "BU": "blue",
    "DB": "dark blue",
    "LB": "light blue",
    "VT": "violet",
    "GY": "grey",
    "WH": "white",
    "PK": "pink",
    "TQ": "turquoise",
    "SR": "silver",
    "SN": "tinned",
}

def _code(value):
    """The code a colour value or a code string stands for."""
    if type(value) == "dict" and value.get("pf") == "colour":
        return value["code"]
    return value

def Colour(code):
    """A conductor colour as a value, for a sheet: `RD`, `GNYE`. A sheet
    loads the constants below rather than writing a code in a string, so a
    colour nobody can paint is an unknown name at the sheet line.

    Args:
      code: the code, solid or striped, as `colour` accepts it.

    Examples:

    ```python
    BNWH = Colour("BNWH")
    ```
    """
    return {"pf": "colour", "code": colour(code)}

def striped(base, *stripes):
    """A striped colour: the base and up to two stripes printed over it.

    Args:
      base: the base colour, a value.
      *stripes: the stripes, base first.

    Examples:

    ```python
    WHBU = striped(WH, BU)
    ```
    """
    return Colour("".join([_code(c) for c in [base] + list(stripes)]))

def colour(code):
    """Check one solid or striped colour code and return it in canonical form.

    "RD" is solid red; "WHBU" and the equivalent "WH/BU" are blue over white,
    base first. Stripe order is part of the identity: WHBU and BUWH are two
    different products, so neither is normalised into the other. Only the codes
    in `COLOUR_NAMES` are accepted, at most three.

    Args:
      code: the code, solid or striped, with or without slashes.

    Examples:

    ```python
    Conductor(colour("WH/BU"), awg(24))
    ```
    """
    code = _code(code)
    if type(code) != "string":
        fail("a colour is a value such as RD or GNYE, or a code; got " + type(code))
    parts = [part for part in code.strip().upper().split("/") if part]
    if len(parts) == 1:
        parts = [parts[0][i:i + 2] for i in range(0, len(parts[0]), 2)]
    if not parts or len(parts) > 3:
        fail("a colour is one base code and up to two stripe codes: " + code)
    unknown = [part for part in parts if part not in COLOUR_NAMES]
    if unknown:
        fail("unknown colour code %s in %s; known codes are %s" %
             (", ".join(unknown), code, ", ".join(sorted(COLOUR_NAMES))))
    if len(parts) != len({part: True for part in parts}):
        fail("a colour cannot repeat a code: " + code)
    return "".join(parts)

def colour_name(code):
    """The plain reading of a code, for diagnostics rather than for drawings.

    Args:
      code: a colour code `colour` accepts.

    Examples:

    ```python
    colour_name("WHBU")  # "blue on white"
    ```
    """
    canonical = colour(code)
    return " on ".join(reversed([COLOUR_NAMES[canonical[i:i + 2]] for i in range(0, len(canonical), 2)]))

# Source: https://en.wikipedia.org/wiki/DIN_47100, cross-checked against
# https://www.elandcables.com/the-cable-lab/faqs/din47100-colour-chart and
# https://www.fscables.com/other/useful_links/colour_codes/din-47100-german-colour-codes.html
# The standard was withdrawn without replacement in November 1998 and is still
# widely followed by cable manufacturers. Cores 45 onwards add a black third
# colour and are not transcribed here; ask for them when a real cable needs them.
_DIN_47100 = [
    "WH", "BN", "GN", "YE", "GY", "PK", "BU", "RD", "BK", "VT",
    "GYPK", "RDBU", "WHGN", "BNGN", "WHYE", "YEBN", "WHGY", "GYBN", "WHPK", "PKBN",
    "WHBU", "BNBU", "WHRD", "BNRD", "WHBK", "BNBK", "GYGN", "YEGY", "PKGN", "YEPK",
    "GNBU", "YEBU", "GNRD", "YERD", "GNBK", "YEBK", "GYBU", "PKBU", "GYRD", "PKRD",
    "GYBK", "PKBK", "BUBK", "RDBK",
]

def din47100(n):
    """The first n core colours of DIN 47100, in order.

    This is a core numbering scheme, not a pair scheme and not a port assignment: core
    11 is grey/pink because it is the eleventh core, not because of what it
    carries. It fails rather than repeating itself, because a colour that
    appears twice in one cable identifies nothing. It is transcribed to core 44.

    Args:
      n: how many cores, from 1.

    Examples:

    ```python
    conductors = {str(i + 1): Conductor(c, mm2(0.5)) for i, c in enumerate(din47100(12))}
    ```
    """
    if type(n) != "int" or n < 1:
        fail("din47100 needs a positive core count")
    if n > len(_DIN_47100):
        fail("din47100 is transcribed to core %d; core %d needs the three-colour rows" %
             (len(_DIN_47100), n))
    return _DIN_47100[:n]

def fixture_conductor_colours(n):
    """A repeating ten-colour palette for fixtures and examples.

    It is not a standard and states nothing about a real product: past ten
    cores it repeats, so two cores in one cable can share a colour. Use
    `din47100` for a scheme with a source, or the manufacturer's own
    construction for a real cable.

    Args:
      n: how many colours.

    Examples:

    ```python
    colours = fixture_conductor_colours(4)
    ```
    """
    return [_DIN_47100[i % 10] for i in range(n)]

"""The old name of `fixture_conductor_colours`. It was never IEC and never about
pairs.
"""
iec_pair_colours = fixture_conductor_colours

# The colours as values, one per code, and the striped ones a sheet uses.
"""Black, as a value."""
BK = Colour("BK")
"""Brown, as a value."""
BN = Colour("BN")
"""Red, as a value."""
RD = Colour("RD")
"""Orange, as a value."""
OG = Colour("OG")
"""Yellow, as a value."""
YE = Colour("YE")
"""Green, as a value."""
GN = Colour("GN")
"""Blue, as a value."""
BU = Colour("BU")
"""Dark blue, as a value: IEC 60204-1 (13.2.4) gives it to DC control
circuits, unearthed, where the machine's wiring is coloured by function."""
DB = Colour("DB")
"""Light blue, as a value: IEC 60204-1 (13.2.3) gives it to the neutral
conductor, which no other conductor may take where it could be confused."""
LB = Colour("LB")
"""Violet, as a value."""
VT = Colour("VT")
"""Grey, as a value."""
GY = Colour("GY")
"""White, as a value."""
WH = Colour("WH")
"""Pink, as a value."""
PK = Colour("PK")
"""Turquoise, as a value."""
TQ = Colour("TQ")
"""Silver, as a value."""
SR = Colour("SR")
"""Tinned, the bare metal of a drain, as a value."""
SN = Colour("SN")
"""Green with a yellow stripe: the protective conductor's colour."""
GNYE = striped(GN, YE)
