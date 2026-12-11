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
    environment::{Methods, MethodsBuilder, MethodsStatic},
    eval::{Arguments, Evaluator},
    starlark_module, starlark_simple_value,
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
    /// How many of its kind's base unit one of it is: a kilohm is 1000
    /// ohms. Nothing a design records is converted by it; `of` reads a
    /// quantity in another unit of its kind, for a module that compares.
    scale: f64,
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
    scale: f64,
    words: &'static str,
    example: &'static str,
) -> Unit {
    Unit {
        name,
        symbol,
        kind,
        scale,
        words,
        whole: None,
        example,
    }
}

/// Every unit, by kind. The prefixes are the ones boards and cabinets use.
pub(crate) const UNITS: &[Unit] = &[
    unit(
        "mm",
        "mm",
        "mm",
        1.0,
        "millimetres, a length",
        "w1 = Wire(\"W1\", length = mm(250))",
    ),
    unit(
        "mm2",
        "mm2",
        "mm2",
        1.0,
        "square millimetres, a cross-section",
        "Core(\"RD\", mm2(0.75))",
    ),
    Unit {
        name: "awg",
        symbol: "AWG",
        kind: "AWG",
        scale: 1.0,
        words: "a wire gauge in AWG, recorded as AWG; the fit check compares it with square millimetres by the equivalence of IEC 60947-1",
        whole: Some((0, 40)),
        example: "Core(\"WHBU\", awg(24))",
    },
    unit(
        "bar",
        "bar",
        "bar",
        1.0,
        "bar, a pressure",
        "GasSupply(\"GN2\", port = supply, pressure = bar(200))",
    ),
    unit(
        "DN",
        "DN",
        "DN",
        1.0,
        "a nominal pipe size",
        "t1 = Tube(\"T1\", length = mm(800), dn = DN(10))",
    ),
    unit(
        "mohm",
        "mΩ",
        "resistance",
        1e-3,
        "milliohms, a resistance",
        "l1 = Inductor(\"L1\", value = uH(4.7), dcr = mohm(50), package = CHIP_1210)",
    ),
    unit(
        "ohm",
        "Ω",
        "resistance",
        1.0,
        "ohms, a resistance",
        "r6 = Resistor(\"R6\", value = ohm(120), package = CHIP_0805)",
    ),
    unit(
        "kohm",
        "kΩ",
        "resistance",
        1e3,
        "kilohms, a resistance",
        "r1 = Resistor(\"R1\", value = kohm(14.7), tolerance = percent(1))",
    ),
    unit(
        "Mohm",
        "MΩ",
        "resistance",
        1e6,
        "megohms, a resistance",
        "r7 = Resistor(\"R7\", value = Mohm(1), package = CHIP_1206)",
    ),
    unit(
        "pF",
        "pF",
        "capacitance",
        1e-12,
        "picofarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = pF(22), dielectric = C0G)",
    ),
    unit(
        "nF",
        "nF",
        "capacitance",
        1e-9,
        "nanofarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = nF(100), voltage = V(16))",
    ),
    unit(
        "uF",
        "µF",
        "capacitance",
        1e-6,
        "microfarads, a capacitance",
        "c1 = Capacitor(\"C1\", value = uF(2.2), voltage = V(100), package = CHIP_1210)",
    ),
    unit(
        "nH",
        "nH",
        "inductance",
        1e-9,
        "nanohenries, an inductance",
        "l1 = Inductor(\"L1\", value = nH(470), package = CHIP_0603)",
    ),
    unit(
        "uH",
        "µH",
        "inductance",
        1e-6,
        "microhenries, an inductance",
        "l1 = Inductor(\"L1\", value = uH(4.7), package = CHIP_1210)",
    ),
    unit(
        "mH",
        "mH",
        "inductance",
        1e-3,
        "millihenries, an inductance",
        "l1 = Inductor(\"L1\", value = mH(1), package = CHIP_2512)",
    ),
    unit(
        "mV",
        "mV",
        "voltage",
        1e-3,
        "millivolts, a voltage",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_voltage = mV(2100))",
    ),
    unit(
        "V",
        "V",
        "voltage",
        1.0,
        "volts, a voltage",
        "c1 = Capacitor(\"C1\", value = nF(100), voltage = V(16))",
    ),
    unit(
        "kV",
        "kV",
        "voltage",
        1e3,
        "kilovolts, a voltage",
        "c1 = Capacitor(\"C1\", value = nF(1), voltage = kV(2), package = CHIP_1812)",
    ),
    unit(
        "uA",
        "µA",
        "current",
        1e-6,
        "microamperes, a current",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_current = uA(500))",
    ),
    unit(
        "mA",
        "mA",
        "current",
        1e-3,
        "milliamperes, a current",
        "d1 = Led(\"D1\", color = GREEN, package = CHIP_0603, forward_current = mA(20))",
    ),
    unit(
        "A",
        "A",
        "current",
        1.0,
        "amperes, a current",
        "d2 = Rectifier(\"D2\", package = DO_214AB, reverse_voltage = V(60), forward_current = A(5))",
    ),
    unit(
        "kA",
        "kA",
        "current",
        1e3,
        "kiloamperes, a current such as a breaking capacity",
        "icu = [AC(current = kA(10), voltage = V(400))]",
    ),
    unit(
        "mW",
        "mW",
        "power",
        1e-3,
        "milliwatts, a power",
        "r2 = Resistor(\"R2\", value = ohm(100), power = mW(125))",
    ),
    unit(
        "W",
        "W",
        "power",
        1.0,
        "watts, a power",
        "d1 = Tvs(\"D1\", reverse_standoff_voltage = V(36), peak_pulse_power = W(600))",
    ),
    unit(
        "kW",
        "kW",
        "power",
        1e3,
        "kilowatts, a power such as a motor's",
        "utilisation = [AC(category = \"AC-3\", power = kW(5.5), voltage = V(400))]",
    ),
    unit(
        "VA",
        "VA",
        "apparent power",
        1.0,
        "volt-amperes, an apparent power such as a transformer's",
        "output = [AC(apparent_power = VA(63), voltage = V(230))]",
    ),
    unit(
        "kVA",
        "kVA",
        "apparent power",
        1e3,
        "kilovolt-amperes, an apparent power",
        "output = [AC(apparent_power = kVA(1.6), voltage = V(230))]",
    ),
    unit(
        "Hz",
        "Hz",
        "frequency",
        1.0,
        "hertz, a frequency",
        "y1 = Crystal(\"Y1\", frequency = Hz(32768), package = XTAL_3215_2PIN)",
    ),
    unit(
        "kHz",
        "kHz",
        "frequency",
        1e3,
        "kilohertz, a frequency",
        "y1 = Crystal(\"Y1\", frequency = kHz(32.768), package = XTAL_3215_2PIN)",
    ),
    unit(
        "MHz",
        "MHz",
        "frequency",
        1e6,
        "megahertz, a frequency",
        "y1 = CrystalGnd(\"Y1\", frequency = MHz(16), package = XTAL_3225_4PIN)",
    ),
    unit(
        "GHz",
        "GHz",
        "frequency",
        1e9,
        "gigahertz, a frequency",
        "fb1 = FerriteBead(\"FB1\", value = ohm(600), frequency = GHz(1), package = CHIP_0603)",
    ),
    unit(
        "percent",
        "%",
        "ratio",
        1.0,
        "per cent, a ratio such as a tolerance",
        "r1 = Resistor(\"R1\", value = kohm(10), tolerance = percent(1))",
    ),
    unit(
        "ms",
        "ms",
        "time",
        1e-3,
        "milliseconds, a time such as a reset pulse",
        "reset = [DC(duration = (ms(50), s(2)))]",
    ),
    unit(
        "s",
        "s",
        "time",
        1.0,
        "seconds, a time such as how long a current is withstood",
        "icw = [AC(current = kA(1), duration = s(1))]",
    ),
    unit(
        "degC",
        "°C",
        "temperature",
        1.0,
        "degrees Celsius, a temperature such as the air about a part",
        "utilisation = [AC(category = \"AC-1\", current = A(25), ambient = degC(40))]",
    ),
    unit(
        "Nm",
        "N·m",
        "torque",
        1.0,
        "newton metres, a torque such as a screw's tightening torque",
        "torque = Nm(1.2)",
    ),
    unit(
        "A2s",
        "A²s",
        "I²t",
        1.0,
        "ampere squared seconds, the Joule integral I²t a fuse or a breaker lets through",
        "let_through = A2s(1500)",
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

/// `quantity` as a number of `unit`: `A.of(mA(500))` is 0.5. A quantity
/// of another kind is refused, and the record is never changed.
pub(crate) fn of(unit: &Unit, quantity: &serde_json::Value) -> anyhow::Result<f64> {
    let value = quantity.get("value").and_then(serde_json::Value::as_f64);
    let given = (quantity.get("unit").and_then(serde_json::Value::as_str)).and_then(recorded);
    let (Some(value), Some(given)) = (value, given) else {
        anyhow::bail!(
            "{}.of takes a quantity, such as {}(1); got {quantity}",
            unit.name,
            unit.name
        );
    };
    ensure!(
        given.kind == unit.kind,
        "{}.of takes a {}, such as {}(1); {value} {} is a {}",
        unit.name,
        unit.kind,
        unit.name,
        given.symbol,
        given.kind
    );
    Ok(value * given.scale / unit.scale)
}

#[starlark_module]
fn unit_methods(builder: &mut MethodsBuilder) {
    /// A quantity of this unit's kind as a number of this unit, for a
    /// module or a solver that compares two values written in different
    /// units: `A.of(mA(500))` is 0.5, `kA.of(A(10000))` is 10. The quantity
    /// itself stays as it was written.
    ///
    /// Examples:
    ///
    /// ```python
    /// fits = A.of(motor_current) <= A.of(setting[1])
    /// ```
    fn of<'v>(this: Value<'v>, quantity: Value<'v>) -> anyhow::Result<f64> {
        let unit = this
            .downcast_ref::<UnitValue>()
            .expect("a unit's method is called on a unit");
        of(unit.unit, &crate::globals::metadata(quantity, 0, false)?)
    }
}

#[starlark_value(type = "unit")]
impl<'v> StarlarkValue<'v> for UnitValue {
    fn get_methods() -> Option<&'static Methods> {
        static RES: MethodsStatic = MethodsStatic::new("unit", unit_methods);
        Some(RES.methods())
    }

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
        vec!["kind".into(), "of".into(), "unit".into(), "units".into()]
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
