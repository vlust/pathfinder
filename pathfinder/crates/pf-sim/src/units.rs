//! Quantities to SI, and what a conductor's gauge and length make of it.
//!
//! A quantity is `{"value": v, "unit": u}`, as `mm(800)` and `ohm(60)` write
//! it. Every number a simulation reads is in SI: metres, square metres,
//! pascal, ohm, ampere, volt, kelvin, seconds.

use serde_json::Value;

/// The resistivity of annealed copper at 20 °C, in ohm metres (IEC 60028).
pub const COPPER: f64 = 1.7241e-8;

/// A quantity's value in SI, or `None` for a unit this crate does not know.
/// A nominal size `DN` is its diameter in metres; an `AWG` gauge is its
/// cross-section in square metres.
pub fn si(value: f64, unit: &str) -> Option<f64> {
    Some(match unit {
        "mm" => value * 1e-3,
        "mm2" => value * 1e-6,
        "bar" => value * 1e5,
        "DN" => value * 1e-3,
        "AWG" => awg_area(value),
        "l" => value * 1e-3,
        "ohm" | "A" | "V" | "K" | "s" | "Pa" | "m" | "m2" | "m3" | "kg" | "W" => value,
        _ => return None,
    })
}

/// A JSON number or quantity in SI, with its unit as written (empty for a
/// bare number).
pub fn quantity(value: &Value) -> Option<(f64, String)> {
    if let Some(number) = value.as_f64() {
        return Some((number, String::new()));
    }
    let object = value.as_object()?;
    let number = object.get("value")?.as_f64()?;
    let unit = object.get("unit")?.as_str()?;
    Some((si(number, unit)?, unit.to_owned()))
}

/// The cross-section of a solid conductor of AWG gauge `n`, in square
/// metres: its diameter is 0.127 mm × 92^((36 − n)/39) (ASTM B258).
pub fn awg_area(n: f64) -> f64 {
    let diameter = 0.127e-3 * 92f64.powf((36.0 - n) / 39.0);
    std::f64::consts::PI / 4.0 * diameter * diameter
}

/// The resistance of a copper conductor of `length` metres and `area`
/// square metres.
pub fn copper(length: f64, area: f64) -> f64 {
    COPPER * length / area
}
