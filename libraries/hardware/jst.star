"""JST wire-to-board connectors, as JST's catalogue pages state them.

A header is the board's half: the housing and crimp contacts that mate with
it are the other half's, on the pigtail that brings the wires.
"""
load("@pf/board.star", "Footprint", "KicadSymbol")
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "PIN_HEADER")

# Source: JST XH connector catalogue pages, eXH.pdf.
_XH = "https://www.jst-mfg.com/product/pdf/eng/eXH.pdf"

"""B7B-XH-A: an XH header, 7 circuits, 2.5 mm pitch, top entry, through hole."""
B7B_XH_A = ComponentType("jst.B7B-XH-A", parent = PIN_HEADER,
    pins = {"p1": "1", "p2": "2", "p3": "3", "p4": "4", "p5": "5", "p6": "6", "p7": "7"},
    part = Part(manufacturer = "JST", mpn = "B7B-XH-A", series = "XH",
        circuits = 7, pitch = mm(2.5), mates = "XHP-7 housing, SXH-001T-P0.6 contacts", datasheet = _XH),
    footprint = Footprint("@hardware/footprints/JST_XH_B7B-XH-A_1x07_P2.50mm_Vertical.kicad_mod"),
    symbol = KicadSymbol("@pf/symbols/Connector_Generic/Conn_01x07.kicad_sym"),
    datasheet = _XH,
    doc = """XH shrouded header, 7 circuits, 2.5 mm pitch, top entry.

    From the specifications, page 1: 3 A per circuit with AWG 22, 250 V,
    -25 °C to +85 °C including the rise from its own current, wires AWG 30
    to 22. The housing it mates with is XHP-7 (page 4), its contacts
    SXH-001T-P0.6 (page 3); the header is on page 5. Circuits are
    numbered 1 to 7 along the row, as the footprint's pads are.
    """)
