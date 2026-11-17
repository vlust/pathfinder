"""Central cable catalogue: a sourced product and simple generic wire specifications."""
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/components.star", "Attribute", "ConductorType")

# Source: https://catalog.belden.com/techdata/EN/9842_techdata.pdf
# Conductor IDs 1..4 are our own identifiers; the product identifies them by colour.
Belden9842 = CableType("hardware.Belden9842",
    parameters = {"a1": "A.1", "a2": "A.2", "a3": "A.3", "a4": "A.4",
                 "b1": "B.1", "b2": "B.2", "b3": "B.3", "b4": "B.4",
                 "aS": "A.S", "bS": "B.S"},
    # The datasheet's conductors are 24 AWG stranded (7x32) tinned copper.
    conductors = {"1": Conductor("WHBU", awg(24), stranding = "stranded"), "2": Conductor("BUWH", awg(24), stranding = "stranded"),
             "3": Conductor("WHOG", awg(24), stranding = "stranded"), "4": Conductor("OGWH", awg(24), stranding = "stranded")},
    pairs = {"P1": ["1", "2"], "P2": ["3", "4"]},
    screens = {"S": {"encloses": ["1", "2", "3", "4"], "layers": ["foil", "braid"], "drain": "D", "drain_gauge": awg(24)}},
    jacket = "PVC", part = {"manufacturer": "Belden", "mpn": "9842"},
    datasheet = "https://catalog.belden.com/techdata/EN/9842_techdata.pdf",
    doc = """Two 24 AWG twisted pairs with an overall foil/braid screen and drain wire.

    aS and bS are the two ends of the overall screen. The drain wire lies
    against the foil for the whole length, so it is at the screen's node
    at both ends and has no ends of its own to connect: landing the drain is
    landing the screen end. The pairs are insulated from each other and from
    the screen. Conductor numbers are our own identifiers; use the specified
    stripe colours to identify them.
    """)
RedWire = CableType("hardware.RedWire05", conductors = {"1": Conductor("RD", mm2(0.5))}, part = {"kind": "conductor"})
BlackWire = CableType("hardware.BlackWire05", conductors = {"1": Conductor("BK", mm2(0.5))}, part = {"kind": "conductor"})

# The wire a wiring policy makes: one conductor whose colour and gauge the
# policy sets for each wire it derives, and whose length a cabinet layout
# estimates. Generic, like hookup_wire: product selection is a later step.
HookupWire = ConductorType("hardware.HookupWire",
    attributes = {
        "colour": Attribute(str, required = True),
        "gauge": Attribute(mm2, required = True),
        "length": Attribute(mm),
        # Hook-up wire for a cabinet is fine-stranded, so its ends take
        # ferrules.
        "stranding": Attribute(str, default = "fine", allowed = ["solid", "stranded", "fine"]),
    },
    part = {"kind": "conductor"},
    doc = """One generic hook-up wire, for wiring inside an enclosure.

    A wiring policy derives these from the nets a sheet states, with the
    colour its convention gives the class and the policy's gauge.
    """)

def hookup_wire(colour, gauge = mm2(0.5)):
    """One generic hook-up wire in a stated colour, for wiring inside an enclosure.

    A colour is a wiring convention, not a property of the product: what a
    drawing uses a colour for is the drawing's own claim. Product selection
    remains an engineering step.
    """
    return CableType("hardware.HookupWire%s%s" % (colour, str(gauge.value).replace(".", "")),
        conductors = {"1": Conductor(colour, gauge, stranding = "fine")}, part = {"kind": "conductor"})

# Three wires that differ only in what is known about them, for demonstrating
# what a contact check can and cannot conclude. Their insulation diameters are
# invented round numbers; a real wire's comes from its datasheet.
ThinWire = CableType("hardware.DemoWire05", part = {"kind": "conductor"},
    conductors = {"1": Conductor("BU", mm2(0.5), insulation = mm(1.6))})
ThickWire = CableType("hardware.DemoWire25", part = {"kind": "conductor"},
    conductors = {"1": Conductor("BN", mm2(2.5), insulation = mm(3.4))})
UnmeasuredWire = CableType("hardware.DemoWire05U", part = {"kind": "conductor"},
    conductors = {"1": Conductor("GN", mm2(0.5))},
    doc = "A 0.5 mm2 wire whose insulation diameter nobody has recorded.")

# Adapters keep stock construction/allocation choices out of system sheets.
load("@pf/generics.star", _GenericCable = "Cable")
def SignalCable(name, ITF, A, B, length, conductor_map = None):
    """Two-core cable; the sheet using it states its circuit-to-core map.

    The field-order default is retained for older configurable examples.
    """
    if len(ITF.fields) != 2:
        fail("SignalCable requires a two-conductor interface")
    return _GenericCable(name = name, ITF = ITF, A = A, B = B, length = length,
        conductor_map = conductor_map if conductor_map != None else {field: str(i + 1) for i, field in enumerate(ITF.fields)},
        conductor_colours = {"1": "WH", "2": "BN"})
