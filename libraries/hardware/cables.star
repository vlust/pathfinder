"""Central cable catalogue: a sourced product and simple generic wire specifications."""
load("@pf/harness.star", "CableType", "Core")

# Source: https://catalog.belden.com/techdata/EN/9842_techdata.pdf
# Core IDs 1..4 are our assembly identifiers; the product identifies them by colour.
Belden9842 = CableType("hardware.Belden9842",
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
RedWire = CableType("hardware.RedWire05", cores = {"1": Core("RD", mm2(0.5))}, part = {"kind": "wire"})
BlackWire = CableType("hardware.BlackWire05", cores = {"1": Core("BK", mm2(0.5))}, part = {"kind": "wire"})

# Assembly adapters keep stock construction/allocation choices out of system sheets.
_GenericCable = Module("@pf/generics/Cable.star")
def SignalCable(name, ITF, A, B, length):
    if len(ITF.fields) != 2:
        fail("SignalCable requires a two-conductor interface")
    return _GenericCable(name = name, ITF = ITF, A = A, B = B, length = length,
        core_map = {field: str(i + 1) for i, field in enumerate(ITF.fields)},
        core_colours = {"1": "WH", "2": "BN"})
