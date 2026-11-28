"""Hydac filters and their clogging indicators, as their data sheets state them.

Why this one: a return line filter with an electrical clogging indicator is
the standard way a power unit tells its controller to change the element;
the Hydac RFM is a mainstream one whose sheet gives the indicator's
switching pressure and electrical data. Read 28 Nov 2026.
"""
load("@pf/sim.star", "Behaviour", "Model", "Status", "attribute", "from_medium", "lpm")
load("@pf/components.star", "Attribute", "ComponentType", "Pin", "Pins", "Port")
load("@pf/specs.star", "Mating", "face_id")
load("@pf/symbols.star", "Accumulator", "AccumulatorSafetyBlock", "ContactNO", "FilterWithIndicator")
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

# --- Accumulators ---------------------------------------------------------------------

_SBO = "https://www.hydac.com/shop/media/catalog/crossbase/PRD_DOC_PRO/PRD_DOC_PRO_3100-00001__SEN__AIN__V30.pdf"
_SBO_MANUAL = "https://www.hydac.com/shop/media/catalog/crossbase/PRD_DOC_BUW/PRD_DOC_BUW_3100-BA-00001__SEUR15__AIN__V17.pdf"
_SAF = "https://hydac.com/shop/media/catalog/crossbase/PRD_DOC_BPR/PRD_DOC_BPR_3551-00001__SEN__AIN__V26.pdf"

# What a model needs, data sheet EN 3.100.30/05.24 and the operating
# instructions INT 3.100.BA14/04.26: nominal volume 0.75 l, "the effective
# gas volume corresponds to the nominal volume" (§4.1.4); 210 bar in carbon
# steel; p2 : p0 at most 8 : 1; precharge p0 <= 0.9 p1, p1 the least
# operating pressure, stated on order at 20 °C; nitrogen. Not stated: a
# polytropic exponent (the sheets refer to catalogue 3.000, not read), so a
# model's is assumed.
"""SBO210-0.75E1/112U-210AK, 3041933: diaphragm accumulator, 0.75 l, 210
bar, G 1/2, rechargeable, precharged to the order's p0."""
SBO210_075E1 = ComponentType("hydac.SBO210-0.75E1_112U-210AK",
    ports = {"port": Port("port", doc = "fluid port, G 1/2 female (form AK)")},
    attributes = {"precharge": Attribute(bar, required = True,
        doc = "nitrogen precharge p0 at 20 °C, gauge, stated on order: at most 0.9 times the least operating pressure")},
    # Its port screws onto a safety block or a manifold.
    construction = ["port"],
    # The gas's exponent is not stated: 1.4, adiabatic, for the quick
    # cycles a pressure loop runs, assumed. The precharge is gauge on the
    # order and absolute in the model.
    model = Model(fluidic = Behaviour("PF.Fluid.Accumulator", ports = {"port": "port"},
        params = {"V0": 0.75e-3, "p0": attribute("precharge", plus = bar(1.01325)), "n": 1.4,
                  "K": from_medium("K"), "rho": from_medium("rho")},
        show = {"pressure": "p", "level": "level"})),
    symbol = Accumulator,
    part = Part(kind = "accumulator", manufacturer = "HYDAC", mpn = "3041933",
        designation = "SBO210-0.75E1/112U-210AK", volume = "0.75 l", max_pressure = bar(210),
        pressure_ratio = "8 : 1", port_thread = "G 1/2", diameter = mm(121), weight = "2.8 kg",
        gas = "nitrogen, class 2.8", datasheet = _SBO),
    part_attributes = {"precharge": "precharge"},
    datasheet = _SBO,
    doc = """Diaphragm accumulator, 0.75 l, 210 bar, NBR diaphragm, carbon steel, G 1/2, rechargeable.

    Precharged with nitrogen to the p0 its order states, at most 0.9 times
    the least operating pressure; it holds oil between that and 210 bar,
    at most eight times p0. Its operating instructions ask for a shut-off,
    a type-tested relief and a release valve between it and the system:
    HYDAC's safety block SAF.
    """)

# The safety block, data sheet EN 3551.25/05.24 pages 1 to 7 and 19: a
# block with a DB12 relief valve (TÜV-set), a main shut-off and a manual
# release valve, up to 400 bar; SAF10M12T150A sets its relief at 150 bar;
# the accumulator screws on with adapter S30, G 1/2 A, 369485. 4.2 kg.
"""SAF10M12T150A, 2121345: safety and shut-off block for an accumulator,
relief set to 150 bar."""
SAF10M12T150A = ComponentType("hydac.SAF10M12T150A",
    ports = {"P": Port("P", doc = "to the system"), "A": Port("A", doc = "the accumulator, on adapter S30 G 1/2 A"),
             "T": Port("T", doc = "the relief's and the release valve's return to tank, piped there separately (EN 3551 section 1.2.2)")},
    nets = [["P", "A"]],
    construction = ["P", "A"],
    symbol = AccumulatorSafetyBlock,
    part = Part(kind = "accumulator-safety-block", manufacturer = "HYDAC", mpn = "2121345",
        designation = "SAF10M12T150A", relief = bar(150), max_pressure = bar(400),
        adapter = "S30 G 1/2 A, 369485", weight = "4.2 kg", datasheet = _SAF),
    datasheet = _SAF,
    doc = """Safety and shut-off block for an accumulator: relief at 150 bar, a main shut-off, a manual release.

    Its shut-off is open in operation, and so the block is the passage its
    net states; its relief, set above the system's working pressure, and
    its release valve are not simulated: a run that needs them states them.
    Both return to tank through T, which is piped there: a relief that
    cannot vent protects nothing.
    """)
