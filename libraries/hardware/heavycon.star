"""Phoenix Contact HEAVYCON heavy-duty connectors, configured by value: a
housing and a contact insert, each its own part, and the crimp contacts a
crimp insert takes.

Every value is read from the item's page on phoenixcontact.com, linked as
its `datasheet`, on 19 Nov 2026. What a page does not state is left out and
said so:

- The HC-B inserts snap into the HEAVYCON STANDARD and EVO housings of
  their type; a housing page lists the insert types it is for. The B10
  housings here take the B10 inserts and no other.
- Every B10 insert here is 10+PE: positions 1 to 10 and PE. Each page's
  schematic diagram shows the mating face: two columns of five, 1 to 5 down
  one and 6 to 10 down the other, PE at the end; a female insert is the
  male's mirror. Its dimensional drawing gives the body as 57 x 27 mm
  (63 x 34 over the fixing flanges) and dimensions no position, so each
  position is the diagram's, scaled onto that body: columns 7 mm apart,
  rows 6.2 mm, PE 23.5 mm from the centre. The B16 insert's diagram was not
  read; its face is drawn as a grid in numbering order.
- The sleeve housing (hood) is the plug side and the panel mounting base
  the receptacle side. Which insert gender sits in which is the sheet's
  choice: the pages pair any male insert with any female one of its type.
- A crimp insert's contacts are not in its scope of supply: each conductor
  takes the CK 2,5-ED contact of its size, bought by whoever builds that
  conductor, and the pages give each one's conductor size in its name and
  in AWG.
"""
load("@pf/connector.star", "Cavity", "Housing", "Insert", "configured")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare", "Crimp")
load("@pf/components.star", "ComponentType", "part_with")
load("@pf/generics.star", "CONNECTOR_HOUSING", "CONTACT", "CONTACT_INSERT")
load("@pf/ratings.star", "Rating")
load("@hardware/ferrules.star", "FERRULES")

FAMILY = "phoenix.HEAVYCON-B"

def _page(slug):
    return "https://www.phoenixcontact.com/en-pc/products/" + slug

# The B10 face, looking at a male insert's mating face, PE up: 1 to 5 down
# the right column, 6 to 10 down the left. A female insert is its mirror.
def _b10(gender):
    side = 1 if gender == "male" else -1
    return ([Cavity(str(n), x = mm(side * 3.5), y = mm(12.4 - 6.2 * (n - 1))) for n in range(1, 6)] +
            [Cavity(str(n), x = mm(-side * 3.5), y = mm(12.4 - 6.2 * (n - 6))) for n in range(6, 11)] +
            [Cavity("PE", x = mm(0), y = mm(23.5))])

_B10_POSITIONS = ("the page's schematic diagram, scaled onto the 57 x 27 mm body of its dimensional drawing; " +
                  "no position is dimensioned")

# --- Housings ----------------------------------------------------------------------

_BWD = _page("housing-hc-sta-b10-bwd-elc-al-1411322")
"""HC-STA-B10-BWD-ELC-AL, 1411322: a panel mounting base with a locking
latch, die-cast aluminium, IP66. 53 x 30.5 x 93.5 mm; the cut-out is 35 x
65 mm. For contact inserts HC-B10, BB18, DD42, M and K8/24."""
HC_STA_B10_BWD = Housing(FAMILY, "HC-STA-B10-BWD-ELC-AL", "receptacle", takes = ["B10"],
    style = "panel mounting base",
    part = ComponentType("phoenix.HC-STA-B10-BWD-ELC-AL", parent = CONNECTOR_HOUSING, datasheet = _BWD, part = Part(
        manufacturer = "Phoenix Contact", mpn = "1411322",
        designation = "HC-STA-B10-BWD-ELC-AL", series = "HEAVYCON STANDARD", shell_size = "B10",
        material = "die-cast aluminum", protection = "IP66", width = mm(53), height = mm(30.5),
        depth = mm(93.5), cutout = (mm(35), mm(65)), front = (mm(53), mm(93.5)), datasheet = _BWD)),
    datasheet = _BWD)

_HLFD = _page("housing-hc-sta-b10-hlfd-1stm25-el-al-1412617")
"""HC-STA-B10-HLFD-1STM25-EL-AL, 1412617: a sleeve housing with a lateral
M25 cable outlet and locking pins, die-cast aluminium, IP66. 44 x 57 x 73
mm. For contact inserts HC-B10, BB18, DD42, M, K8/24 and HV03."""
HC_STA_B10_HLFD = Housing(FAMILY, "HC-STA-B10-HLFD-1STM25-EL-AL", "plug", takes = ["B10"],
    style = "sleeve housing",
    part = ComponentType("phoenix.HC-STA-B10-HLFD-1STM25-EL-AL", parent = CONNECTOR_HOUSING, datasheet = _HLFD, part = Part(
        manufacturer = "Phoenix Contact", mpn = "1412617",
        designation = "HC-STA-B10-HLFD-1STM25-EL-AL", series = "HEAVYCON STANDARD", shell_size = "B10",
        material = "die-cast aluminum", protection = "IP66", cable_entry = "1x M25, lateral",
        width = mm(44), height = mm(57), depth = mm(73), datasheet = _HLFD)),
    datasheet = _HLFD)

# --- Landings ----------------------------------------------------------------------

def _screw(url):
    # "for flexible conductors with or without ferrules": the page says
    # nothing of solid ones, so no form takes a solid end.
    return Landing(gauge = [(mm2(0.5), mm2(2.5)), (awg(20), awg(14))], insulation = UNLIMITED,
        strip = (mm(8), mm(8)),
        forms = [Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(2.5))]),
                 Form(Bare, stranding = "fine")],
        source = url)

def _push_in(url):
    # "only use flexible conductors with ferrules".
    return Landing(gauge = [(mm2(0.14), mm2(2.5)), (awg(26), awg(14))], insulation = UNLIMITED,
        strip = (mm(8), mm(10)),
        forms = [Form(FERRULES, stranding = "fine", gauge = [(mm2(0.14), mm2(2.5))])],
        source = url)

def _ck(mpn, designation, size, gauge, slug):
    url = _page(slug)
    return Crimp(part_with(CONTACT, manufacturer = "Phoenix Contact", mpn = mpn,
        designation = designation, datasheet = url), gauge = [size, gauge])

# The CK 2,5-ED contacts the crimp inserts' pages list: pins (ST) for the
# male insert, sockets (BU) for the female. The conductor size is the
# designation's; each page gives it in AWG.
CK_PINS = [
    _ck("1663572", "CK2,5-ED-0,50ST AG", mm2(0.5), awg(20), "crimp-contact-ck25-ed-050st-ag-1663572"),
    _ck("1663585", "CK2,5-ED-0,75ST AG", mm2(0.75), awg(18), "crimp-contact-ck25-ed-075st-ag-1663585"),
    _ck("1663598", "CK2,5-ED-1,00ST AG", mm2(1), awg(18), "crimp-contact-ck25-ed-100st-ag-1663598"),
    _ck("1663608", "CK2,5-ED-1,50ST AG", mm2(1.5), awg(16), "crimp-contact-ck25-ed-150st-ag-1663608"),
    _ck("1663611", "CK2,5-ED-2,50ST AG", mm2(2.5), awg(14), "crimp-contact-ck25-ed-250st-ag-1663611"),
]
CK_SOCKETS = [
    _ck("1663640", "CK2,5-ED-0,50BU AG", mm2(0.5), awg(20), "crimp-contact-ck25-ed-050bu-ag-1663640"),
    _ck("1663653", "CK2,5-ED-0,75BU AG", mm2(0.75), awg(18), "crimp-contact-ck25-ed-075bu-ag-1663653"),
    _ck("1663666", "CK2,5-ED-1,00BU AG", mm2(1), awg(18), "crimp-contact-ck25-ed-100bu-ag-1663666"),
    _ck("1663679", "CK2,5-ED-1,50BU AG", mm2(1.5), awg(16), "crimp-contact-ck25-ed-150bu-ag-1663679"),
    _ck("1663682", "CK2,5-ED-2,50BU AG", mm2(2.5), awg(14), "crimp-contact-ck25-ed-250bu-ag-1663682"),
]

def _crimp(url, contacts):
    return Landing(gauge = [(mm2(0.5), mm2(4)), (awg(20), awg(12))], insulation = UNLIMITED,
        strip = (mm(7.5), mm(7.5)), forms = [Form(contacts)], source = url)

# --- Inserts -----------------------------------------------------------------------

def _insert(name, mpn, slug, gender, landing, height, size = "B10", length = 64, cavities = None,
            doc = None):
    url = _page(slug)
    cavities = cavities or _b10(gender)
    b10 = size == "B10"
    return Insert(FAMILY, name, gender, cavities = cavities, landing = landing(url), size = size,
        outline = (mm(27), mm(57)) if b10 else None, positions = _B10_POSITIONS if b10 else None,
        arrangement = "HC-%s %s+PE" % (size, len(cavities) - 1),
        part = ComponentType("phoenix." + name.replace(" ", ""), parent = CONTACT_INSERT, datasheet = url, part = Part(
            manufacturer = "Phoenix Contact", mpn = mpn, designation = name,
            series = "HC-B", shell_size = size, gender = gender, rated_voltage = [Rating(voltage = V(500))],
            rated_current = A(16), width = mm(34), height = mm(height), depth = mm(length), datasheet = url)),
        datasheet = url, doc = doc)

"""HC-B 10-I-UT-M, 1648173: male, 10+PE, screw, 0.5 to 2.5 mm², 500 V 16 A."""
HC_B10_I_UT_M = _insert("HC-B 10-I-UT-M", "1648173", "contact-insert-hc-b-10-i-ut-m-1648173", "male", _screw, 32)
"""HC-B 10-I-UT-F, 1648186: female, 10+PE, screw, 0.5 to 2.5 mm², 500 V 16 A."""
HC_B10_I_UT_F = _insert("HC-B 10-I-UT-F", "1648186", "contact-insert-hc-b-10-i-ut-f-1648186", "female", _screw, 34.6)
"""HC-B10-I-PT-M, 1407730: male, 10+PE, push-in, ferrules only, 0.14 to 2.5 mm²."""
HC_B10_I_PT_M = _insert("HC-B10-I-PT-M", "1407730", "contact-insert-hc-b10-i-pt-m-1407730", "male", _push_in, 34.4)
"""HC-B10-I-PT-F, 1407729: female, 10+PE, push-in, ferrules only, 0.14 to 2.5 mm²."""
HC_B10_I_PT_F = _insert("HC-B10-I-PT-F", "1407729", "contact-insert-hc-b10-i-pt-f-1407729", "female", _push_in, 37)
"""HC-B 10-I-CT-M, 1648212: male, 10+PE, crimp, 0.5 to 4 mm²; CK 2,5-ED pins
bought apart."""
HC_B10_I_CT_M = _insert("HC-B 10-I-CT-M", "1648212", "contact-insert-hc-b-10-i-ct-m-1648212", "male",
    lambda url: _crimp(url, CK_PINS), 32)
"""HC-B 10-I-CT-F, 1648225: female, 10+PE, crimp, 0.5 to 4 mm²; CK 2,5-ED
sockets bought apart."""
HC_B10_I_CT_F = _insert("HC-B 10-I-CT-F", "1648225", "contact-insert-hc-b-10-i-ct-f-1648225", "female",
    lambda url: _crimp(url, CK_SOCKETS), 34.6)
"""HC-B 16-I-UT-M, 1648238: male, 16+PE, screw. A B16 insert, which no B10
housing takes."""
HC_B16_I_UT_M = _insert("HC-B 16-I-UT-M", "1648238", "contact-insert-hc-b-16-i-ut-m-1648238", "male", _screw, 32,
    size = "B16", length = 84, cavities = [Cavity(str(n)) for n in range(1, 17)] + [Cavity("PE")])

def Heavycon(name, housing, insert, purpose = None, tag = None, **given):
    """One HEAVYCON connector: a housing and an insert, each chosen by value
    and each on the bill. A housing that does not take the insert's type
    stops the build at the sheet line.

    Args:
      name: the connector's name.
      housing: `HC_STA_B10_BWD` on a wall, `HC_STA_B10_HLFD` on a cable.
      insert: an insert of the housing's type, `HC_B10_I_UT_F`.
      purpose: what this one is for.
      tag: its tag on drawings.
      **given: per position `face1` to `face10`, `facePE`, and `back1` to
        `backPE`; or the face whole, `face = wall`, an instance of the
        interface its mate carries, with fields `pin1` to `pin10` and `PE`.

    Examples:

    ```python
    x20 = Heavycon("X20", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
        face1 = skid.fill_out, back1 = fill.out)
    ```
    """
    return configured(name, housing, insert,
        type_name = "phoenix.HEAVYCON.%s.%s" % (housing["role"], insert["name"].replace(" ", "_")),
        parts = [{"role": "housing", "part": housing["part"]}], purpose = purpose, tag = tag, **given)
