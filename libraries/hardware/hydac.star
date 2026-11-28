"""Hydac filters and their clogging indicators, as their data sheets state them.

Why this one: a return line filter with an electrical clogging indicator is
the standard way a power unit tells its controller to change the element;
the Hydac RFM is a mainstream one whose sheet gives the indicator's
switching pressure and electrical data. Read 28 Nov 2026.
"""
load("@pf/sim.star", "Behaviour", "Model", "Status", "from_medium", "lpm")
load("@pf/components.star", "ComponentType", "Pin", "Pins", "Port")
load("@pf/specs.star", "Mating", "face_id")
load("@pf/symbols.star", "ContactNO", "FilterWithIndicator")
load("@hardware/interfaces.star", "DigitalIn24V")

_RFM = "https://www.hydac.com/download/rfm-return-line-filter-with-2-hole-mounting-1000443441-en.pdf"
_VMF = "https://hydac.com/download/filter-clogging-indicators-1000443439-en.pdf"

# The indicator's connector: a female connector to DIN EN 175301-803 on a
# male connection (E 7.050.15, page 7), terminals 1, 2, 3 and earth.
EN175301_803 = "DIN EN 175301-803"
_TERMINALS = ["1", "2", "3", "PE"]

# What a model needs, the RFM sheet (EN 7.106.17/05.22) and the indicator's
# (E 7.050.15/11.16): nominal pressure 10 bar (7 bar with an indicator,
# code V); bypass cracking at 3.0 bar; the indicator switches at 2.0 bar
# (-0.3 bar) of pressure across the element; element gradient 7.31
# mbar/(l/min) for size 75, ON 10 µm, at 30 mm²/s; Qmax 90 l/min with G 3/4
# ports. Not stated: which terminal pair is normally open in words; the
# sheet's symbol shows 1 as the common, its blade on 2 at rest: read off the
# drawing, 1-2 opens and 1-3 closes when the element clogs.
"""RFM ON 75 V C 10 C 1.X: return line filter, size 75, 10 µm, G 3/4, with
an electrical clogging indicator VMF 2 C."""
RFM_ON_75_V_C_10_C1 = ComponentType("hydac.RFM-ON-75-V-C-10-C1.X",
    ports = {"inlet": Port("in", doc = "return line in, G 3/4"),
             "outlet": Port("out", doc = "to the reservoir, below the oil")},
    pins = {
        "common": Pin("face.1", doc = "1: the change-over contact's common, as the symbol shows it"),
        "nc": Pin("face.2", optional = True, doc = "2: closed to 1 at rest, as the symbol shows it"),
        "no": Pin("face.3", optional = True, doc = "3: closed to 1 when the element is clogged, as the symbol shows it"),
        "pe": Pin("face.PE", optional = True, doc = "earth terminal"),
        "clogged": Pins(DigitalIn24V, feed = "face.1", sig = "face.3",
            doc = "the contact a digital input reads: closes at 2 bar across the element"),
    },
    mating = Mating(face = ["face." + t for t in _TERMINALS], family = EN175301_803, role = "receptacle",
        cavities = _TERMINALS, mates_with = [face_id(EN175301_803, "plug")],
        correspondence = {t: t for t in _TERMINALS}, gender = "male", arrangement = "2+PE (3 terminals)",
        source = _VMF),
    # The sheet's numbers above; the element's drop at 40 l/min is its
    # gradient times that flow at 30 mm²/s (the class scales it linearly).
    # The bypass once open is the class's default, assumed. The indicator
    # is a Status: the model says when it switches, and its contact closes 1
    # to 3, read off the symbol.
    model = Model(
        fluidic = Behaviour("PF.Fluid.Filter", ports = {"a": "in", "b": "out"},
            params = {"Q_rated": lpm(40), "dp_clean": bar(40 * 7.31e-3), "dp_switch": bar(2.0),
                      "dp_bypass": bar(3.0), "rho": from_medium("rho")},
            outputs = ["clogged"], show = {"flow": "Q"}),
        electrical = Behaviour("PF.Electrical.Contact", ports = {"a": "face.1", "b": "face.3"},
            inputs = {"closed": "clogged"}),
        circuits = {"clogged": Status("clogged")}),
    symbol = {"fluidic": FilterWithIndicator(inlet = "in", outlet = "out"),
              "electrical": ContactNO(a = "face.1", b = "face.3")},
    part = Part(kind = "return-line-filter", manufacturer = "Hydac", designation = "RFM ON 75 V C 10 C 1.X",
        element = "0075 R 010 ON", indicator = "VMF 2 C.X, electrical, 2.0 bar", rating = "10 µm Optimicron",
        bypass = bar(3), nominal_pressure = bar(7), port_thread = "G 3/4", weight = "0.90 kg",
        connector = EN175301_803, datasheet = _RFM),
    datasheet = _RFM,
    doc = """Return line filter, size 75, 10 µm, G 3/4, with an electrical clogging indicator switching at 2 bar.

    The element's bypass opens at 3 bar, so a clogged filter does not burst
    but stops filtering; the indicator warns first, at 2 bar across the
    element. Its switch is a change-over contact, up to 230 V, 6 A ohmic at
    24 V DC, on a DIN EN 175301-803 connector. Which terminal is normally
    open is read off the sheet's symbol, not stated in its text: 1 the
    common, 2 closed at rest, 3 closed when clogged. Filter rated 10 bar,
    7 bar with the indicator.
    """)
