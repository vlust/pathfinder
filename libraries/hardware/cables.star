"""Central cable catalogue: a sourced product and simple generic wire specifications."""
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/colours.star", "din47100", _colour = "colour")
load("@pf/components.star", "Attribute", "ConductorType")

# Source: https://catalog.belden.com/techdata/EN/9842_techdata.pdf
# Conductor IDs 1..4 are our own identifiers; the product identifies them by colour.
Belden9842 = CableType("hardware.Belden9842",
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

"""A conductor's stranding as a value a sheet loads, so a misspelt one is an
unknown name at its line: solid, class 2 stranded, fine-stranded."""
SOLID = "solid"
STRANDED = "stranded"
FINE = "fine"

def hookup_wire(colour, gauge = mm2(0.5), stranding = FINE):
    """One generic hook-up wire in a stated colour, `hookup_wire(GNYE)`, for
    wiring inside an enclosure.

    A colour is a wiring convention, not a property of the product: what a
    drawing uses a colour for is the drawing's own claim. Product selection
    remains an engineering step. Fine-stranded by default, the control wire
    that takes a ferrule; `stranding = STRANDED` is the class 2 power wire
    a screw terminal rated for solid or stranded conductors takes bare.
    """
    code = _colour(colour)
    if stranding not in ["solid", "stranded", "fine"]:
        fail("a hook-up wire is solid, stranded or fine")
    suffix = "" if stranding == "fine" else stranding.capitalize()
    return CableType("hardware.HookupWire%s%s%s" % (code, str(gauge.value).replace(".", ""), suffix),
        conductors = {"1": Conductor(code, gauge, stranding = stranding)}, part = {"kind": "conductor"})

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

def din_cable(conductors, gauge = mm2(0.5), jacket = "PUR", stranding = "fine"):
    """A generic cable of `conductors` conductors of one gauge, numbered 1 up
    and coloured by DIN 47100 in that order. Generic: product selection is a
    later step. A sheet whose number of conductors comes from its
    configuration gets its cable type here.

    Args:
      conductors: how many, 1 to 44.
      gauge: every conductor's cross-section.
      jacket: the jacket material.
      stranding: the conductors' stranding, which a port reads to finish an
        end; fine, as a flexible control cable is specified, by default.

    Examples:

    ```python
    Cable8 = din_cable(8)
    w1 = Cable8("W1", length = mm(18000))
    ```
    """
    colours = din47100(conductors)
    return CableType("hardware.DinCable%dx%s" % (conductors, str(gauge.value).replace(".", "")),
        conductors = {str(i + 1): Conductor(code, gauge, stranding = stranding) for i, code in enumerate(colours)},
        jacket = jacket, part = {"colour_scheme": "DIN 47100"},
        doc = "A generic cable of %d conductors, %s mm2, numbered and coloured by DIN 47100." % (
            conductors, gauge.value))

"""A generic two-conductor signal cable, 0.5 mm²: conductor 1 white, 2 brown."""
TwoCore05 = din_cable(2)
