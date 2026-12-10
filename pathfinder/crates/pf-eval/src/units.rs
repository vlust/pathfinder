//! The units a sheet writes a quantity in: one table, and one callable
//! value per row.
//!
//! A quantity is a number and the unit it was written in: `kohm(14.7)` is
//! `{"value": 14.7, "unit": "kΩ"}` in the design, and nothing converts it,
//! so `kohm(1)` and `ohm(1000)` are two values. Each unit is a builtin named
//! as an engineer says it, and used as a type (`Attribute(ohm)`,
//! `config("limit", mm)`) it stands for its kind: every quantity whose unit
//! measures the same thing, so `Attribute(ohm)` takes `kohm(14.7)` too, and
//! a capacitance is refused at the line that passes it.
use std::fmt;

use allocative::Allocative;
use anyhow::ensure;
use starlark::{
    docs::{DocFunction, DocItem, DocMember, DocParam, DocParams, DocStringKind},
    environment::GlobalsBuilder,
    eval::{Arguments, Evaluator},
    starlark_simple_value,
    typing::Ty,
    values::{
        starlark_value, structs::AllocStruct, Heap, NoSerialize, ProvidesStaticType,
        StarlarkPagablePanic, StarlarkValue, Value, ValueLike,
    },
};

/// One unit: what a sheet calls, what the design records, and what it
/// measures.
#[derive(Debug, PartialEq)]
pub(crate) struct Unit {
    /// The builtin a sheet calls: `kohm`.
    pub name: &'static str,
    /// The unit the design records, as an engineer writes it: `kΩ`.
    pub symbol: &'static str,
    /// What it measures. Units of one kind are one type; each of the five
    /// that came first is its own kind, named by its symbol, which is what
    /// type records have always said.
    pub kind: &'static str,
    /// The unit in words, for its documentation: `kilohms`.
    words: &'static str,
    /// Whole numbers in this range only: a wire gauge.
    whole: Option<(i64, i64)>,
    /// One use, for its documentation.
    example: &'static str,
}

const fn unit(
    name: &'static str,
    symbol: &'static str,
    kind: &'static str,
    words: &'static str,
    example: &'static str,
) -> Unit {
    Unit {
        name,
        symbol,
        kind,
        words,
        whole: None,
        example,
    }
}

/// Every unit, by kind. The prefixes are the ones boards use.
pub(crate) const UNITS: &[Unit] = &[
    unit(
        "mm",
        "mm",
        "mm",
        "millimetres, a length",
        "w1 = Wire(\"W1\", length = mm(250))",
    ),
    unit(
        "mm2",
        "mm2",
        "mm2",
        "square millimetres, a cross-section",
        "Core(\"RD\", mm2(0.75))",
    ),
    Unit {
        name: "awg",
        symbol: "AWG",
        kind: "AWG",
        words: "a wire gauge in AWG, recorded as AWG; the fit check compares it with square millimetres by the equivalence of IEC 60947-1",
        whole: Some((0, 40)),
        example: "Core(\"WHBU\", awg(24))",
    },
    unit(
        "bar",
        "bar",
        "bar",
        "bar, a pressure",
        "GasSupply(\"GN2\", port = supply, pressure = bar(200))",
    ),
    unit(
        "DN",
        "DN",
        "DN",
        "a nominal pipe size",
        "t1 = Tube(\"T1\", length = mm(800), dn = DN(10))",
    ),
    unit(
        "mohm",
        "mΩ",
        "resistance",
        "milliohms, a resistance",
        "l1 = Inductor(\"L1\", value = uH(4.7), dcr = mohm(50), package = CHIP_1210)",
    ),
    unit(
        "ohm",
        "Ω",
        "resistance",
        "ohms, a resistance",
        "r6 = Resistor(\"R6\", value = ohm(120), package = CHIP_0805)",
    ),
    unit(
        "kohm",
        "kΩ",
        "resistance",
        "kilohms, a resistance",
        "r1 = Resistor(\"R1\", value = kohm(14.7), tolerance = percent(1))",
    ),
    unit(
        "Mohm",
        "MΩ",
        "resistance",
        "megohms, a resistance",
        "r7 = Resistor(\"R7\", value = Mohm(1), package = CHIP_1206)",
    ),
    unit(
        "pF",
        "pF",
        "capacitance",
        "picofarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = pF(22), dielectric = C0G)",
    ),
    unit(
        "nF",
        "nF",
        "capacitance",
        "nanofarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = nF(100), voltage = V(16))",
    ),
    unit(
        "uF",
        "µF",
        "capacitance",
        "microfarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = uF(2.2), voltage = V(100), package = CHIP_1210)",
    ),
    unit(
        "nH",
        "nH",
        "inductance",
        "nanohenries, an inductance",
        "l1 = Inductor(\"L1\", value = nH(470), package = CHIP_0603)",
    ),
    unit(
        "uH",
        "µH",
        "inductance",
        "microhenries, an inductance",
        "l1 = Inductor(\"L1\", value = uH(4.7), package = CHIP_1210)",
    ),
    unit(
        "mH",
        "mH",
        "inductance",
        "millihenries, an inductance",
        "l1 = Inductor(\"L1\", value = mH(1), package = CHIP_2512)",
    ),
    unit(
        "mV",
        "mV",
        "voltage",
        "millivolts, a voltage",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_voltage = mV(2100))",
    ),
    unit(
        "V",
        "V",
        "voltage",
        "volts, a voltage",
        "c1 = Capacitor(\"C1\", value = nF(100), voltage = V(16))",
    ),
    unit(
        "kV",
        "kV",
        "voltage",
        "kilovolts, a voltage",
        "c1 = Capacitor(\"C1\", value = nF(1), voltage = kV(2), package = CHIP_1812)",
    ),
    unit(
        "uA",
        "µA",
        "current",
        "microamperes, a current",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_current = uA(500))",
    ),
    unit(
        "mA",
        "mA",
        "current",
        "milliamperes, a current",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_current = mA(20))",
    ),
    unit(
        "A",
        "A",
        "current",
        "amperes, a current",
        "d2 = Rectifier(\"D2\", package = DO_214AB, reverse_voltage = V(60), forward_current = A(5))",
    ),
    unit(
        "mW",
        "mW",
        "power",
        "milliwatts, a power",
        "r2 = Resistor(\"R2\", value = ohm(100), power = mW(125))",
    ),
    unit(
        "W",
        "W",
        "power",
        "watts, a power",
        "d1 = Tvs(\"D1\", reverse_standoff_voltage = V(36), peak_pulse_power = W(600))",
    ),
    unit(
        "Hz",
        "Hz",
        "frequency",
        "hertz, a frequency",
        "y1 = Crystal(\"Y1\", frequency = Hz(32768), package = XTAL_3215_2PIN)",
    ),
    unit(
        "kHz",
        "kHz",
        "frequency",
        "kilohertz, a frequency",
        "y1 = Crystal(\"Y1\", frequency = kHz(32.768), package = XTAL_3215_2PIN)",
    ),
    unit(
        "MHz",
        "MHz",
        "frequency",
        "megahertz, a frequency",
        "y1 = CrystalGnd(\"Y1\", frequency = MHz(16), package = XTAL_3225_4PIN)",
    ),
    unit(
        "GHz",
        "GHz",
        "frequency",
        "gigahertz, a frequency",
        "fb1 = FerriteBead(\"FB1\", value = ohm(600), frequency = GHz(1), package = CHIP_0603)",
    ),
    unit(
        "percent",
        "%",
        "ratio",
        "per cent, a ratio such as a tolerance",
        "r1 = Resistor(\"R1\", value = kohm(10), tolerance = percent(1))",
    ),
];

/// The unit a builtin's name calls.
pub(crate) fn named(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.name == name)
}

/// The unit a design records as `symbol`.
pub(crate) fn recorded(symbol: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.symbol == symbol)
}

/// A quantity recorded in `symbol` as the unit of its kind with no prefix,
/// for comparing quantities written in different units: `kΩ` as `Ω` times
/// 10³, `µF` as `F` times 10⁻⁶. A kind named by its own symbol (`mm`,
/// `mm2`, `AWG`, `bar`, `DN`) is its own unit. None for a symbol no unit
/// records.
pub fn base_unit(value: f64, symbol: &str) -> Option<(f64, &'static str)> {
    let unit = recorded(symbol)?;
    if unit.kind == unit.symbol || unit.kind == "ratio" {
        return Some((value, unit.symbol));
    }
    let mut chars = unit.symbol.chars();
    let exponent = match chars.next()? {
        'p' => -12,
        'n' => -9,
        'µ' => -6,
        'm' => -3,
        'k' => 3,
        'M' => 6,
        'G' => 9,
        _ => return Some((value, unit.symbol)),
    };
    let base = chars.as_str();
    if base.is_empty() {
        return Some((value, unit.symbol));
    }
    // Divided rather than multiplied by a power below one, so 2.2 µF is
    // 2.2e-6 F and not 2.2000000000000003e-6.
    let scaled = if exponent < 0 {
        value / 10f64.powi(-exponent)
    } else {
        value * 10f64.powi(exponent)
    };
    Some((scaled, base))
}

/// Whether `json`, a value as the design records it, is a quantity of
/// `kind`: a number and a unit of it.
pub(crate) fn is_quantity_of(json: &serde_json::Value, kind: &str) -> bool {
    json.get("value").is_some_and(|v| v.is_number())
        && (json.get("unit").and_then(|v| v.as_str()))
            .and_then(recorded)
            .is_some_and(|unit| unit.kind == kind)
}

/// One unit as a value: called, it makes a quantity; as a type, it is its
/// kind.
#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct UnitValue {
    #[allocative(skip)]
    pub unit: &'static Unit,
}
starlark_simple_value!(UnitValue);

impl fmt::Display for UnitValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.unit.name)
    }
}

impl UnitValue {
    fn make<'v>(&self, value: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let name = self.unit.name;
        match self.unit.whole {
            Some((low, high)) => {
                let whole = value.unpack_i32().map(i64::from);
                ensure!(
                    whole.is_some_and(|n| (low..=high).contains(&n)),
                    "{name} expects an integer from {low} to {high}"
                );
            }
            None => {
                ensure!(
                    matches!(value.get_type(), "int" | "float")
                        && value.to_json_value()?.is_number(),
                    "{name} expects a finite number"
                );
            }
        }
        Ok(heap.alloc(AllocStruct([
            ("value", value),
            ("unit", heap.alloc(self.unit.symbol)),
        ])))
    }
}

#[starlark_value(type = "unit")]
impl<'v> StarlarkValue<'v> for UnitValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "unit" => Some(heap.alloc(self.unit.symbol)),
            "kind" => Some(heap.alloc(self.unit.kind)),
            // The units of its kind, as the design records them: what a
            // quantity's `unit` has to be for this type to take it.
            "units" => Some(
                heap.alloc(
                    UNITS
                        .iter()
                        .filter(|unit| unit.kind == self.unit.kind)
                        .map(|unit| unit.symbol)
                        .collect::<Vec<_>>(),
                ),
            ),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["kind".into(), "unit".into(), "units".into()]
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other
            .downcast_ref::<Self>()
            .is_some_and(|other| other.unit == self.unit))
    }

    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let heap = eval.heap();
        (|| {
            args.no_named_args().map_err(|e| e.into_anyhow())?;
            let positions: Vec<_> = args.positions(heap).map_err(|e| e.into_anyhow())?.collect();
            ensure!(
                positions.len() == 1,
                "{} takes one number: {}(10)",
                self.unit.name,
                self.unit.name
            );
            self.make(positions[0], heap)
        })()
        .map_err(starlark::Error::new_other)
    }

    fn documentation(&self) -> DocItem {
        let unit = self.unit;
        let same: Vec<&str> = (UNITS.iter())
            .filter(|other| other.kind == unit.kind && other.name != unit.name)
            .map(|other| other.name)
            .collect();
        let kind = if same.is_empty() {
            String::new()
        } else {
            format!(
                " As a type it is every {}, written in it or in {}.",
                unit.kind,
                same.join(", ")
            )
        };
        let doc = format!(
            "A quantity in {}, recorded as `{{\"value\": ..., \"unit\": \"{}\"}}` and never converted.{kind}\n\n\
             Examples:\n\n```python\n{}\n```\n",
            unit.words, unit.symbol, unit.example
        );
        let params = DocParams {
            pos_only: vec![DocParam {
                name: "value".into(),
                docs: starlark::docs::DocString::from_docstring(
                    DocStringKind::Rust,
                    match unit.whole {
                        Some(_) => "the gauge, an integer",
                        None => "the number, in this unit",
                    },
                ),
                typ: Ty::any(),
                default_value: None,
            }],
            ..DocParams::default()
        };
        DocItem::Member(DocMember::Function(DocFunction::from_docstring(
            DocStringKind::Rust,
            params,
            Ty::any(),
            Some(&doc),
        )))
    }
}

/// Every unit as a builtin of its name.
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    for unit in UNITS {
        builder.set(unit.name, UnitValue { unit });
    }
}

#[cfg(test)]
mod tests {
    use super::base_unit;

    #[test]
    fn a_quantity_is_compared_in_the_unit_of_its_kind() {
        assert_eq!(base_unit(14.7, "kΩ"), Some((14700.0, "Ω")));
        assert_eq!(base_unit(2.2, "µF"), Some((2.2e-6, "F")));
        assert_eq!(base_unit(50.0, "mΩ"), Some((0.05, "Ω")));
        assert_eq!(base_unit(16.0, "MHz"), Some((16e6, "Hz")));
        assert_eq!(base_unit(24.0, "V"), Some((24.0, "V")));
        // A kind named by its own symbol has no prefix to take off.
        assert_eq!(base_unit(45.0, "mm"), Some((45.0, "mm")));
        assert_eq!(base_unit(1.5, "mm2"), Some((1.5, "mm2")));
        assert_eq!(base_unit(1.0, "%"), Some((1.0, "%")));
        assert_eq!(base_unit(1.0, "Nm"), None);
    }
}
