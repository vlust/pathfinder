"""Aerospace wire, cable and splices to military and SAE specifications, as
the pages linked from each type state them.

- M22759/16 wire: ETFE insulated, tinned copper, 600 V, 150 °C. Its
  stranding and finished diameter per gauge are Allied Wire & Cable's
  pages (min and max O.D.). The colour is the part number's last digit,
  the MIL-STD-681 code: 0 black, 1 brown, 2 red, 3 orange, 4 yellow,
  5 green, 6 blue, 7 violet, 8 grey, 9 white; `M22759_16_20_2` is
  M22759/16-20-2, 20 AWG red.
- M27500-22SB2T23: two M22759/32 22 AWG conductors, a tinned copper braid
  at 85 % coverage, an XL-ETFE jacket, 0.128 in max O.D. (Allied Wire &
  Cable; its conductors' 0.045 in max O.D. is that page's for M22759/32-22).
  It has no drain wire: its screen is terminated on a backshell, or left
  free.
- The other M27500 cables: 2, 3 and 4 conductors of 20 AWG, 3 of 22 AWG,
  each M22759/32, tinned copper braid at 85 %, white XL-ETFE jacket, 600
  V, 150 °C (Allied Wire & Cable). Only the 2-conductor pages state a
  maximum O.D.; the others' is not stated, so their diameter is left out.
- The conductor colours of every M27500 here are MIL-DTL-27500H 1.2.1.1
  and table III A: the "-" after M27500 is "the preferred identification
  method using Table III A" (3.4.1: white insulation with coloured spiral
  stripes), whose wires are 1 white, 2 blue, 3 orange, 4 green, each a
  stripe on white but the first. Table III B (red, blue, yellow, green) is
  the "F" code's. The scanned table is page 16 of
  https://everyspec.com/MIL-SPECS/MIL-SPECS-MIL-DTL/MIL-DTL-27500H_6247/.
- M81824/1 environment resistant in-line crimp splices: dash 1 for 26 to
  20 AWG, dash 2 for 20 to 16 AWG, as the SAE AS81824/1 cross references
  of Sumitomo and TE (D-436) state.
"""
load("@pf/components.star", "ComponentType")
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/specs.star", "Landing")
load("@pf/terminations.star", "Crimp")
load("@pf/colours.star", "colour_name")

_AWC = "https://www.awcwire.com/product/"

# The MIL-STD-681 colour code, the last digit of the part number.
_COLOURS = ["BK", "BN", "RD", "OG", "YE", "GN", "BU", "VT", "GY", "WH"]
_M22759_16 = {22: ("19/34", 1.37), 20: ("19/32", 1.57), 16: ("19/29", 2.06)}

def _m22759_16(gauge, code):
    stranding, od = _M22759_16[gauge]
    colour = _COLOURS[code]
    url = _AWC + "m22759_16-%d" % gauge
    return CableType("milspec.M22759_16_%d_%d" % (gauge, code),
        conductors = {"1": Conductor(colour, awg(gauge), insulation = mm(od), stranding = "stranded")},
        part = {"kind": "conductor", "standard": "SAE AS22759/16", "mpn": "M22759/16-%d-%d" % (gauge, code),
                "stranding": stranding, "insulation": "ETFE", "colour": colour, "datasheet": url},
        datasheet = url,
        doc = "M22759/16 wire, %d AWG, %s tinned copper, ETFE, %s; %s mm max O.D." % (
            gauge, stranding, colour_name(colour), od))

# M22759/16-22-n: 22 AWG, 19/34, 1.37 mm max O.D. (0.054 in), in each MIL-STD-681 colour.
M22759_16_22_0 = _m22759_16(22, 0)
M22759_16_22_1 = _m22759_16(22, 1)
M22759_16_22_2 = _m22759_16(22, 2)
M22759_16_22_3 = _m22759_16(22, 3)
M22759_16_22_4 = _m22759_16(22, 4)
M22759_16_22_5 = _m22759_16(22, 5)
M22759_16_22_6 = _m22759_16(22, 6)
M22759_16_22_7 = _m22759_16(22, 7)
M22759_16_22_8 = _m22759_16(22, 8)
M22759_16_22_9 = _m22759_16(22, 9)

# M22759/16-20-n: 20 AWG, 19/32, 1.57 mm max O.D. (0.062 in), in each MIL-STD-681 colour.
M22759_16_20_0 = _m22759_16(20, 0)
M22759_16_20_1 = _m22759_16(20, 1)
M22759_16_20_2 = _m22759_16(20, 2)
M22759_16_20_3 = _m22759_16(20, 3)
M22759_16_20_4 = _m22759_16(20, 4)
M22759_16_20_5 = _m22759_16(20, 5)
M22759_16_20_6 = _m22759_16(20, 6)
M22759_16_20_7 = _m22759_16(20, 7)
M22759_16_20_8 = _m22759_16(20, 8)
M22759_16_20_9 = _m22759_16(20, 9)

# M22759/16-16-n: 16 AWG, 19/29, 2.06 mm max O.D. (0.081 in), in each MIL-STD-681 colour.
M22759_16_16_0 = _m22759_16(16, 0)
M22759_16_16_1 = _m22759_16(16, 1)
M22759_16_16_2 = _m22759_16(16, 2)
M22759_16_16_3 = _m22759_16(16, 3)
M22759_16_16_4 = _m22759_16(16, 4)
M22759_16_16_5 = _m22759_16(16, 5)
M22759_16_16_6 = _m22759_16(16, 6)
M22759_16_16_7 = _m22759_16(16, 7)
M22759_16_16_8 = _m22759_16(16, 8)
M22759_16_16_9 = _m22759_16(16, 9)

_M27500 = _AWC + "m27500-22sb2t23"

"""M27500-22SB2T23: a screened pair of 22 AWG XL-ETFE conductors, tinned
copper braid, white XL-ETFE jacket, 3.25 mm max O.D. (0.128 in). Conductor 1
is white and conductor 2 white with a blue stripe (MIL-DTL-27500H table
III A); aS and bS are the screen's two ends."""
M27500_22SB2T23 = CableType("milspec.M27500_22SB2T23",
    conductors = {"1": Conductor("WH", awg(22), insulation = mm(1.14), stranding = "stranded"),
                  "2": Conductor("WHBU", awg(22), insulation = mm(1.14), stranding = "stranded")},
    pairs = {"P1": ["1", "2"]},
    screens = {"S": {"encloses": ["1", "2"], "layers": ["braid"]}},
    jacket = "XL-ETFE", diameter = mm(3.25),
    part = {"standard": "NEMA WC 27500", "mpn": "M27500-22SB2T23", "shield": "tinned copper braid, 85 %",
            "colour_code": "MIL-DTL-27500H table III A"},
    datasheet = _M27500,
    doc = """A screened, jacketed pair of 22 AWG XL-ETFE conductors, 600 V, 150 °C.

    Each conductor is M22759/32-22, 19/34, 1.14 mm max O.D. (0.045 in, Allied
    Wire & Cable's page for it); the cable's maximum O.D. is 0.128 in. It
    has no drain wire.
    """)

# MIL-DTL-27500H table III A, the preferred method: wire 1 white, then
# white with a blue, an orange, a green stripe.
_TABLE_III_A = ["WH", "WHBU", "WHOG", "WHGN"]
# The finished diameter of each M22759/32 conductor, Allied Wire & Cable's
# pages for M22759/32-22 (0.045 in) and -20 (0.052 in) max O.D.
_M22759_32 = {22: ("19/34", 1.14), 20: ("19/32", 1.32)}

def _m27500(gauge, count, diameter):
    stranding, od = _M22759_32[gauge]
    mpn = "M27500-%dSB%dT23" % (gauge, count)
    url = _AWC + mpn.lower()
    ids = [str(n + 1) for n in range(count)]
    return CableType("milspec.M27500_%dSB%dT23" % (gauge, count),
        conductors = {i: Conductor(_TABLE_III_A[n], awg(gauge), insulation = mm(od), stranding = "stranded")
                      for n, i in enumerate(ids)},
        screens = {"S": {"encloses": ids, "layers": ["braid"]}},
        jacket = "XL-ETFE", diameter = diameter,
        part = {"standard": "NEMA WC 27500", "mpn": mpn, "shield": "tinned copper braid, 85 %",
                "conductor": "M22759/32-%d, %s" % (gauge, stranding), "colour_code": "MIL-DTL-27500H table III A"} |
               ({} if diameter != None else {"diameter": "not stated by the page"}),
        datasheet = url,
        doc = """%d screened %d AWG XL-ETFE conductors, tinned copper braid, white XL-ETFE jacket, 600 V, 150 °C.

        Each conductor is M22759/32-%d, %s, %s mm max O.D. Coloured by
        MIL-DTL-27500H table III A: %s. %s It has no drain wire.
        """ % (count, gauge, gauge, stranding, od, ", ".join(["%s %s" % (i, _TABLE_III_A[n]) for n, i in enumerate(ids)]),
               ("Max O.D. %s mm." % diameter.value) if diameter != None else "The page states no max O.D."))

"""M27500-22SB3T23: three screened 22 AWG conductors, white, white-blue,
white-orange; the page states no max O.D."""
M27500_22SB3T23 = _m27500(22, 3, None)
"""M27500-20SB2T23: a screened pair of 20 AWG conductors, white and
white-blue, 3.61 mm max O.D. (0.142 in)."""
M27500_20SB2T23 = _m27500(20, 2, mm(3.61))
"""M27500-20SB3T23: three screened 20 AWG conductors; the page states no
max O.D."""
M27500_20SB3T23 = _m27500(20, 3, None)
"""M27500-20SB4T23: four screened 20 AWG conductors; the page states no
max O.D."""
M27500_20SB4T23 = _m27500(20, 4, None)

def _splice(dash, sides, gauge, url):
    names = {"a": "A", "b": "B1", "c": "B2"} if sides == 3 else {"a": "A", "b": "B"}
    return ComponentType("milspec.M81824_1_%d%s" % (dash, "_Y" if sides == 3 else ""),
        pins = names,
        nets = [{"name": "barrel", "ports": list(names.values())}],
        part = Part(kind = "splice", standard = "SAE AS81824/1", mpn = "M81824/1-%d" % dash,
            wire_range = gauge, datasheet = url),
        # Each end is crimped into the splice's own barrel: the splice is the
        # part, so the crimp adds none.
        landing = {marking: Landing(contact = Crimp(gauge = [gauge]), source = url) for marking in names.values()},
        datasheet = url,
        doc = """M81824/1-%d environment resistant in-line crimp splice, %s.

        An in-line splice has two sides, A and B; its markings say which side
        each end enters, A or B1 and B2 where two ends share side B.
        """ % (dash, "%s to %s AWG" % (gauge[0].value, gauge[1].value)))

_SPLICE = "https://skygeek.com/sumitomo-h-cr-436-37-sealed-crimp-kit-blue-20-16awg-110-id-m81824-1-2.html"

"""M81824/1-1, 26 to 20 AWG, one end on side A and one on side B."""
M81824_1_1 = _splice(1, 2, (awg(26), awg(20)), _SPLICE)
"""M81824/1-1 with two ends on side B: what joins two returns into one."""
M81824_1_1_Y = _splice(1, 3, (awg(26), awg(20)), _SPLICE)
