"""Central cable catalogue: a sourced product and simple generic wire specifications."""
load("@pf/harness.star", "CableType", "Core")

# Source: https://catalog.belden.com/techdata/EN/9842_techdata.pdf
# Core IDs 1..4 are our assembly identifiers; the product identifies them by colour.
Belden9842 = CableType("hardware.Belden9842",
    pin_names = {"a1": "A.1", "a2": "A.2", "a3": "A.3", "a4": "A.4",
                 "b1": "B.1", "b2": "B.2", "b3": "B.3", "b4": "B.4",
                 "aS": "A.S", "bS": "B.S", "aD": "A.D", "bD": "B.D"},
    cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24)),
             "3": Core("WHOG", awg(24)), "4": Core("OGWH", awg(24))},
    pairs = {"P1": ["1", "2"], "P2": ["3", "4"]},
    shields = {"S": {"cores": ["1", "2", "3", "4"], "layers": ["foil", "braid"], "drain": "D", "drain_gauge": awg(24)}},
    jacket = "PVC", part = {"manufacturer": "Belden", "mpn": "9842"},
    datasheet = "https://catalog.belden.com/techdata/EN/9842_techdata.pdf",
    doc = """Two 24 AWG twisted pairs with an overall foil/braid screen and drain wire.

    A.S/B.S are the overall screen ends; A.D/B.D are its bonded drain wire.
    The pairs are insulated from each other and from the screen. Core numbers
    are assembly identifiers; use the specified stripe colours to identify them.
    """)
_WIRE_PINS = {"a": "A.1", "b": "B.1"}
RedWire = CableType("hardware.RedWire05", pin_names = _WIRE_PINS, cores = {"1": Core("RD", mm2(0.5))}, part = {"kind": "wire"})
BlackWire = CableType("hardware.BlackWire05", pin_names = _WIRE_PINS, cores = {"1": Core("BK", mm2(0.5))}, part = {"kind": "wire"})

def hookup_wire(colour, gauge = mm2(0.5)):
    """One generic hook-up wire in a stated colour, for wiring inside an enclosure.

    A colour is a wiring convention, not a property of the product: what a
    drawing uses a colour for is the drawing's own claim. Product selection
    remains an engineering step.
    """
    return CableType("hardware.HookupWire%s%s" % (colour, str(gauge.value).replace(".", "")),
        pin_names = _WIRE_PINS, cores = {"1": Core(colour, gauge)}, part = {"kind": "wire"})

# Three wires that differ only in what is known about them, for demonstrating
# what a contact check can and cannot conclude. Their insulation diameters are
# invented round numbers; a real wire's comes from its datasheet.
ThinWire = CableType("hardware.DemoWire05", pin_names = _WIRE_PINS, part = {"kind": "wire"},
    cores = {"1": Core("BU", mm2(0.5), insulation = mm(1.6))})
ThickWire = CableType("hardware.DemoWire25", pin_names = _WIRE_PINS, part = {"kind": "wire"},
    cores = {"1": Core("BN", mm2(2.5), insulation = mm(3.4))})
UnmeasuredWire = CableType("hardware.DemoWire05U", pin_names = _WIRE_PINS, part = {"kind": "wire"},
    cores = {"1": Core("GN", mm2(0.5))},
    doc = "A 0.5 mm2 wire whose insulation diameter nobody has recorded.")

# Assembly adapters keep stock construction/allocation choices out of system sheets.
load("@pf/generics.star", _GenericCable = "Cable")
def SignalCable(name, ITF, A, B, length, core_map = None):
    """Two-core cable; assemblies should state their circuit-to-core map.

    The field-order default is retained for older configurable examples.
    """
    if len(ITF.fields) != 2:
        fail("SignalCable requires a two-conductor interface")
    return _GenericCable(name = name, ITF = ITF, A = A, B = B, length = length,
        core_map = core_map if core_map != None else {field: str(i + 1) for i, field in enumerate(ITF.fields)},
        core_colours = {"1": "WH", "2": "BN"})
