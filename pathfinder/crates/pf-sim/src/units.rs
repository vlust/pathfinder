//! Quantities to SI, and what a conductor's gauge and length make of it.
//!
//! A quantity is `{"value": v, "unit": u}`, as `mm(800)` and `ohm(60)` write
//! it. Every number a simulation reads is in SI: metres, square metres,
//! pascal, ohm, ampere, volt, kelvin, seconds, radians, newtons, watts,
//! hertz, cubic metres per second. A unit a person reads in, `bar`, `mm`,
//! `deg`, `rpm`, `l/min`, is one of the SI unit's display units: [`base`]
//! names which.

use serde_json::Value;

/// The resistivity of annealed copper at 20 °C, in ohm metres (IEC 60028).
pub const COPPER: f64 = 1.7241e-8;

/// A quantity's value in SI, or `None` for a unit this crate does not know.
/// A nominal size `DN` is its diameter in metres; an `AWG` gauge is its
/// cross-section in square metres.
pub fn si(value: f64, unit: &str) -> Option<f64> {
    if unit == "AWG" {
        return Some(awg_area(value));
    }
    let (_, factor) = scale(unit)?;
    Some(value * factor)
}

/// The SI unit a unit is a multiple of, and the factor: `bar` is 1e5 `Pa`,
/// `rpm` is 2π/60 `rad/s`. `DN` is a diameter in metres, `AWG` a
/// cross-section ([`awg_area`]), not a multiple.
pub fn scale(unit: &str) -> Option<(&'static str, f64)> {
    use std::f64::consts::PI;
    Some(match unit {
        "m" | "mm" | "DN" => ("m", if unit == "m" { 1.0 } else { 1e-3 }),
        "m2" => ("m2", 1.0),
        "mm2" | "AWG" => ("m2", 1e-6),
        "m3" => ("m3", 1.0),
        "l" => ("m3", 1e-3),
        "Pa" => ("Pa", 1.0),
        "bar" => ("Pa", 1e5),
        "ohm" => ("ohm", 1.0),
        "A" => ("A", 1.0),
        "mA" => ("A", 1e-3),
        "V" => ("V", 1.0),
        "K" => ("K", 1.0),
        "s" => ("s", 1.0),
        "ms" => ("s", 1e-3),
        "kg" => ("kg", 1.0),
        "kg/s" => ("kg/s", 1.0),
        "W" => ("W", 1.0),
        "kW" => ("W", 1e3),
        "rad" => ("rad", 1.0),
        "deg" => ("rad", PI / 180.0),
        "rad/s" => ("rad/s", 1.0),
        "rpm" => ("rad/s", 2.0 * PI / 60.0),
        "Hz" => ("Hz", 1.0),
        "N" => ("N", 1.0),
        "kN" => ("N", 1e3),
        "N.m" => ("N.m", 1.0),
        "m/s" => ("m/s", 1.0),
        "m3/s" => ("m3/s", 1.0),
        "l/min" => ("m3/s", 1e-3 / 60.0),
        _ => return None,
    })
}

/// The SI unit a value read in `unit` is held in on the bus: `Pa` for a
/// signal in `bar`. A unit pf-sim does not know is its own.
pub fn base(unit: &str) -> &str {
    scale(unit).map_or(unit, |(base, _)| base)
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
