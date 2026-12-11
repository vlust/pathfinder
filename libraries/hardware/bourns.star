"""Bourns parts for boards, as their datasheets state them: a TVS array, a
TVS diode, a chip fuse and a power inductor."""
load("@pf/board.star", "DO_214AA", "Footprint", "KicadSymbol", "Tvs")
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "DIODE", "FUSE", "INDUCTOR")
load("@pf/ratings.star", "DC")

_SM712 = "https://www.bourns.com/docs/Product-Datasheets/CDSOT23-SM712.pdf"
_SF1206S = "https://www.bourns.com/docs/Product-Datasheets/SF-1206S.pdf"
_SRN4018 = "https://www.bourns.com/docs/Product-Datasheets/SRN4018.pdf"
_SMBJ = "https://www.bourns.com/docs/Product-Datasheets/SMBJ.pdf"

"""CDSOT23-SM712: an asymmetric TVS array for an RS-485 line pair, in SOT-23."""
CDSOT23_SM712 = ComponentType("bourns.CDSOT23-SM712", parent = DIODE,
    pins = {"line1": "1", "line2": "2", "common": "3"},
    part = Part(manufacturer = "Bourns", mpn = "CDSOT23-SM712", package = "SOT-23", function = "TVS",
        configuration = "array",
        datasheet = _SM712),
    footprint = Footprint("@hardware/footprints/SOT-23.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/SM712_SOT23.kicad_sym"),
    datasheet = _SM712,
    doc = """TVS array for RS-485: each line clamps at +12 V and -7 V working against the common pin.

    From the characteristics, page 1: from pin 1 or 2 to pin 3, working
    12 V and breakdown 13.3 V at least; from pin 3 to pin 1 or 2, working
    7 V and breakdown 7.5 V. So pins 1 and 2 are the lines and pin 3 the
    common, ground. 400 W and 17 A for 8/20 µs. The SOT-23 numbering is
    the dimension drawing's, page 2.
    """)

"""SMBJ36A: a 600 W unidirectional TVS diode, 36 V standoff, in SMB (DO-214AA)."""
SMBJ36A = ComponentType("bourns.SMBJ36A", parent = Tvs,
    part = Part(manufacturer = "Bourns", mpn = "SMBJ36A", package = DO_214AA, reverse_standoff_voltage = V(36),
        peak_pulse_power = W(600), datasheet = _SMBJ),
    datasheet = _SMBJ,
    doc = """TVS diode, unidirectional, 36 V working, 600 W peak pulse at 10/1000 µs, SMB.

    The SMBJ series is 600 W in DO-214AA; the A suffix is the
    unidirectional part with its breakdown voltage within 5 %. Pad 1 is
    the cathode, the banded end, and Zener's generic Tvs makes it.
    """)

"""SF-1206S300-2: a 3 A slow-blow chip fuse, 63 V DC, 1206."""
SF_1206S300 = ComponentType("bourns.SF-1206S300-2", parent = FUSE,
    pins = {"p1": "1", "p2": "2"},
    part = Part(manufacturer = "Bourns", mpn = "SF-1206S300-2", package = "1206",
        rated_current = A(3), characteristic = "slow blow", rated_voltage = [DC(voltage = V(63))],
        breaking_capacity = [DC(current = A(50), voltage = V(63))], datasheet = _SF1206S),
    footprint = Footprint("@hardware/footprints/Fuse_1206_3216Metric.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/Fuse_Small.kicad_sym"),
    datasheet = _SF1206S,
    doc = """Thin film chip fuse, slow blow, 3 A, rated 63 V DC with 50 A interrupting.

    From the electrical characteristics, page 1: 3 A carries for 4 hours at
    least and 250 % clears within 5 seconds; 0.023 Ω typical. The series is
    63 V up to 3 A and 32 V above it. The two ends are interchangeable.
    """)

"""SRN4018-220M: a 22 µH semi-shielded power inductor, 4 x 4 mm, 1.8 mm high at most."""
SRN4018_220M = ComponentType("bourns.SRN4018-220M", parent = INDUCTOR,
    pins = {"p1": "1", "p2": "2"},
    part = Part(manufacturer = "Bourns", mpn = "SRN4018-220M", inductance = "22 µH",
        datasheet = _SRN4018),
    footprint = Footprint("@hardware/footprints/L_Bourns-SRN4018.kicad_mod"),
    symbol = KicadSymbol("@pf/symbols/Device/L_Small.kicad_sym"),
    datasheet = _SRN4018,
    doc = """Power inductor, 22 µH ±20 %, 0.348 Ω, 0.9 A rms and 0.95 A saturation.

    From the electrical specifications, page 1: saturation is where the
    inductance has dropped 30 %, and the rms current gives 40 °C of rise.
    The two ends are interchangeable.
    """)
