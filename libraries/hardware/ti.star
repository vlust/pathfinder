"""Texas Instruments integrated circuits, as their datasheets state them.

Each type maps its pins, named for what they do, to the pad numbers of the
package it is ordered in; a pad number is what ties the schematic to the
footprint. Every pinout here was read from the datasheet linked on the
type, at the page its doc names, and checked against the footprint's pads.
Where a package has an exposed pad, its doc says what the pad is and the
footprint's number for it, which the datasheet does not give.
"""
load("@pf/board.star", "Footprint", "KicadSymbol")
load("@pf/components.star", "ComponentType")

# Source: THVD14xx datasheet, SLLSEY3E, revised May 2019.
_THVD1450 = "https://www.ti.com/lit/ds/symlink/thvd1450.pdf"
# Source: LMR16006 datasheet, SNVSA24, October 2014.
_LMR16006 = "https://www.ti.com/lit/ds/symlink/lmr16006.pdf"
# Source: TPS272C45 datasheet, SLVSF24C, revised May 2023.
_TPS272C45 = "https://www.ti.com/lit/ds/symlink/tps272c45.pdf"
# Source: LM317M, LM317MQ datasheet, SLVS297R, revised May 2026.
_LM317M = "https://www.ti.com/lit/ds/symlink/lm317m.pdf"

"""THVD1450DR: a half-duplex RS-485 transceiver for 3.3 V or 5 V, in SOIC-8."""
THVD1450 = ComponentType("ti.THVD1450",
    pins = {"r": "1", "re_n": "2", "de": "3", "d": "4", "gnd": "5", "a": "6", "b": "7", "vcc": "8"},
    part = Part(kind = "rs485-transceiver", manufacturer = "Texas Instruments", mpn = "THVD1450DR",
        package = "SOIC-8", datasheet = _THVD1450),
    footprint = Footprint("@hardware/footprints/SOIC-8_3.9x4.9mm_P1.27mm.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/THVD1450D.kicad_sym"),
    datasheet = _THVD1450,
    doc = """Half-duplex RS-485 transceiver, 3 V to 5.5 V supply, ±18 kV IEC ESD on the bus pins.

    Pins from the pin functions table, page 5, D package: R receive data
    out, RE active-low receiver enable with an internal pull-up, DE driver
    enable with an internal pull-down, D driver data in, A and B the bus.
    The bus pins take -18 V to +18 V (page 8, absolute maximum ratings).
    Its receiver is failsafe high on an open, shorted or idle bus without
    bias resistors (pages 19 to 21).
    """)

"""LMR16006XDDCR: a 60 V, 0.6 A step-down regulator, 0.7 MHz, in SOT-23-THIN 6."""
LMR16006X = ComponentType("ti.LMR16006X",
    pins = {"cb": "1", "gnd": "2", "fb": "3", "shdn_n": "4", "vin": "5", "sw": "6"},
    part = Part(kind = "buck-regulator", manufacturer = "Texas Instruments", mpn = "LMR16006XDDCR",
        package = "SOT-23-THIN (DDC) 6", datasheet = _LMR16006),
    footprint = Footprint("@hardware/footprints/TSOT-23-6.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/LMR16006YQ.kicad_sym"),
    datasheet = _LMR16006,
    doc = """Step-down regulator, 4 V to 60 V in, up to 0.6 A out, 0.7 MHz (the X version).

    Pins from the pin functions table, page 3: CB the bootstrap capacitor
    to SW, FB the feedback divider, SHDN the enable (high-voltage tolerant,
    pulled up inside, low to shut down), VIN, SW. VIN, SHDN and SW take
    65 V (page 4, absolute maximum ratings). The output is set by
    VOUT = 0.765 V × (1 + R1 / R2), page 9. It is non-synchronous: it
    needs a Schottky catch diode from SW to ground (page 13).
    """)

"""TPS272C45BRHFR: a dual 45 mΩ high-side switch for 24 V industrial loads,
in VQFN-24 (RHF), version B."""
TPS272C45B = ComponentType("ti.TPS272C45B",
    pins = {"out1": ["1", "2", "3"], "out2": ["5", "6", "7"], "vs": ["8", "9", "23", "24"],
            "nc1": "4", "nc2": "22", "flt_n": "10", "sns": "11", "dia_en": "12", "sel": "13",
            "latch": "14", "en2": "15", "en1": "16", "gnd": ["17", "19", "25"], "ilimd": "18",
            "ilim2": "20", "ilim1": "21"},
    part = Part(kind = "high-side-switch", manufacturer = "Texas Instruments", mpn = "TPS272C45BRHFR",
        package = "VQFN-24 (RHF)", datasheet = _TPS272C45),
    footprint = Footprint("@hardware/footprints/Texas_RHF0024A_VQFN-24-1EP_4x5mm_P0.5mm_EP2.65x3.65mm.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/TPS272C45B.kicad_sym"),
    datasheet = _TPS272C45,
    doc = """Dual smart high-side switch, 45 mΩ, for 24 V industrial outputs, version B.

    Pins from figure 6-2 (version B) and the pin functions table, pages 4
    and 5: OUT1 on 1 to 3, OUT2 on 5 to 7, VS on 8, 9, 23 and 24, FLT open
    drain on 10, SNS the current sense on 11, DIA_EN 12, SEL 13, LATCH 14,
    EN2 15, EN1 16, ILIMD 18, ILIM2 20, ILIM1 21, no connection on 4 and 22.
    Version B has no VDD: pins 17 and 19 are both GND. The PowerPad goes to
    device GND; the footprint numbers it 25, which the datasheet does not.

    VS takes 60 V and VS to OUT 48 V (page 7); DC operation is 6 V to 36 V,
    and the device expects a 36 V TVS on the supply (page 41). ENx, DIA_EN
    and SEL read high from 2 V and are pulled down inside, 1.5 MΩ (page 11).
    A resistor from ILIMx to GND sets that channel's current limit,
    ICL = 20.5 A·kΩ / RILIM, 5 kΩ to 40 kΩ (pages 10 and 22). SNS sources
    about 0.83 mA per ampere of load, and 3.3 mA to 5.5 mA on a fault
    (page 10). Its own clamp demagnetises an inductive load: at least
    200 mJ in one pulse at 125 °C, half that repetitively (page 27).
    """)

"""LM317MDCYR: a 0.5 A adjustable linear regulator, -40 °C to 125 °C, in SOT-223."""
LM317M = ComponentType("ti.LM317M",
    pins = {"adjust": "1", "output": "2", "input": "3"},
    part = Part(kind = "linear-regulator", manufacturer = "Texas Instruments", mpn = "LM317MDCYR",
        package = "SOT-223 (DCY)", datasheet = _LM317M),
    footprint = Footprint("@hardware/footprints/SOT-223-3_TabPin2.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/LM317_SOT-223.kicad_sym"),
    datasheet = _LM317M,
    doc = """Adjustable three-pin regulator, 0.5 A, used here as a current limiter.

    Pins from figure 4-1, page 3: ADJUST 1, OUTPUT 2 and the tab, INPUT 3.
    The footprint numbers the tab 2 as well, so `output` is both. The input
    may be 40 V above the output at most (page 3, absolute maximum ratings),
    and it is specified from -40 °C to 125 °C junction (page 4). The
    reference between OUTPUT and ADJUST is 1.2 V to 1.3 V, and ADJUST draws
    at most 100 µA (page 5): a resistor R from OUTPUT to ADJUST, with the
    load on ADJUST, limits the load to 1.25 V / R.
    """)
