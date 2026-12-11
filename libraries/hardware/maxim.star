"""Maxim Integrated (now Analog Devices) integrated circuits, as their
datasheets state them.

The datasheet read is a copy of the MAX31865 datasheet, 19-6478 Rev 3,
7/15, as Maxim published it; the link below is Analog Devices' current
address for it, which did not answer when this library was written, so the
revision there may be later.
"""
load("@pf/board.star", "Footprint", "KicadSymbol")
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "IC")

_MAX31865 = "https://www.analog.com/media/en/technical-documentation/data-sheets/MAX31865.pdf"

"""MAX31865AAP+: an RTD-to-digital converter for PT100 to PT1000, in SSOP-20."""
MAX31865 = ComponentType("maxim.MAX31865", parent = IC,
    pins = {"drdy_n": "1", "dvdd": "2", "vdd": "3", "bias": "4", "refin_p": "5", "refin_n": "6",
            "isensor": "7", "force_p": "8", "force2": "9", "rtdin_p": "10", "rtdin_n": "11",
            "force_n": "12", "gnd2": "13", "sdi": "14", "sclk": "15", "cs_n": "16", "sdo": "17",
            "dgnd": "18", "gnd1": "19", "nc": "20"},
    part = Part(manufacturer = "Analog Devices (Maxim)", mpn = "MAX31865AAP+",
        package = "SSOP-20", datasheet = _MAX31865),
    footprint = Footprint("@hardware/footprints/SSOP-20_5.3x7.2mm_P0.65mm.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/MAX31865xAP.kicad_sym"),
    datasheet = _MAX31865,
    doc = """RTD-to-digital converter: 15-bit, SPI, for 2-, 3- and 4-wire platinum RTDs.

    Pins from the pin description, page 8, SSOP column: DRDY 1, DVDD 2,
    VDD 3, BIAS 4, REFIN+ 5, REFIN- 6, ISENSOR 7, FORCE+ 8, FORCE2 9,
    RTDIN+ 10, RTDIN- 11, FORCE- 12, GND2 13, SDI 14, SCLK 15, CS 16,
    SDO 17, DGND 18, GND1 19, N.C. 20 (do not connect). The SSOP package
    (A20+1) is outline 21-0056, page 25.

    For a 2-wire RTD (typical application circuit, page 24): BIAS to
    REFIN+, the reference resistor from REFIN+ to REFIN-, ISENSOR to
    REFIN-, FORCE+ and RTDIN+ to one end of the RTD, RTDIN- and FORCE- to
    the other, FORCE2 to ground, and 100 nF across RTDIN+ and RTDIN- for a
    PT100. The reference is four times R0: 400 Ω for a PT100 (page 10). VDD
    and DVDD are 3.0 V to 3.6 V and each takes 0.1 µF (pages 2 and 8).
    FORCE+, FORCE2, FORCE-, RTDIN+ and RTDIN- take ±50 V (page 2). SPI modes
    1 and 3 (page 16); SDO is high impedance while CS is high (page 17).
    """)
