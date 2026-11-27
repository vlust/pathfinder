//! A map: rows that each carry one slot's value into another, changed on the
//! way. A driver for a simulated device, and the scaling between a device's
//! channel and the signal an operator reads, are both a table of these.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use serde::{Deserialize, Serialize};

use crate::{Bus, Participant, SlotId};

/// One row: read `from`, change it by `via`, write `to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub via: Transform,
}

/// What a row does to the value it carries.
///
/// Written as `"copy"` or `{"linear": {"gain": …}}`, the kind as the one key:
/// a kind beside the fields cannot be read back once `serde_json`'s
/// `arbitrary_precision` is on, as it is in the `pf` binary.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transform {
    /// The value as it is.
    #[default]
    Copy,
    /// `gain * value + offset`, then held within `min` and `max` where given.
    Linear {
        gain: f64,
        #[serde(default)]
        offset: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
    },
    /// 1 when the value is above `level`, else 0.
    Above { level: f64 },
    /// A temperature in kelvin as the resistance in ohm of a Pt100
    /// (IEC 60751).
    KelvinToPt100,
    /// A Pt100's resistance in ohm as its temperature in kelvin.
    Pt100ToKelvin,
}

impl Transform {
    /// The value this transform makes of `v`.
    pub fn apply(&self, v: f64) -> f64 {
        match *self {
            Transform::Copy => v,
            Transform::Linear {
                gain,
                offset,
                min,
                max,
            } => {
                let mut y = gain * v + offset;
                if let Some(lo) = min {
                    y = y.max(lo);
                }
                if let Some(hi) = max {
                    y = y.min(hi);
                }
                y
            }
            Transform::Above { level } => {
                if v > level {
                    1.0
                } else {
                    0.0
                }
            }
            Transform::KelvinToPt100 => kelvin_to_pt100(v),
            Transform::Pt100ToKelvin => pt100_to_kelvin(v),
        }
    }
}

/// The Callendar–Van Dusen coefficients of IEC 60751 and a Pt100's
/// resistance at 0 °C.
const R0: f64 = 100.0;
const A: f64 = 3.9083e-3;
const B: f64 = -5.775e-7;
const C: f64 = -4.183e-12;
const ZERO_C: f64 = 273.15;

/// A Pt100's resistance in ohm at `kelvin`, by IEC 60751.
///
/// The standard covers −200 °C to 850 °C. Outside it the polynomial is
/// extrapolated as it stands: it stays monotonic down to 20 K, but its
/// resistance crosses zero near 31 K (−242 °C) and is negative below, which
/// no real sensor reads. A simulation of cryogenic plant wants a measured
/// table there instead.
pub fn kelvin_to_pt100(kelvin: f64) -> f64 {
    let t = kelvin - ZERO_C;
    let c = if t < 0.0 {
        C * (t - 100.0) * t * t * t
    } else {
        0.0
    };
    R0 * (1.0 + A * t + B * t * t + c)
}

/// The temperature in kelvin at which a Pt100 reads `ohm`, the inverse of
/// [`kelvin_to_pt100`] (and extrapolated as it is).
///
/// At or above 0 °C the quadratic is solved in closed form. Below, that
/// solution starts a Newton iteration on the full polynomial, which settles
/// well inside a microkelvin in a few steps across 20 K to 273 K.
pub fn pt100_to_kelvin(ohm: f64) -> f64 {
    let quad = (-A + (A * A - 4.0 * B * (1.0 - ohm / R0)).sqrt()) / (2.0 * B);
    if ohm >= R0 {
        return quad + ZERO_C;
    }
    // Below the quadratic's reach (past its vertex) the square root is NaN;
    // start from the straight line instead.
    let mut t = if quad.is_finite() {
        quad
    } else {
        (ohm / R0 - 1.0) / A
    };
    for _ in 0..50 {
        let f = R0 * (1.0 + A * t + B * t * t + C * (t - 100.0) * t * t * t) - ohm;
        let df = R0 * (A + 2.0 * B * t + C * (4.0 * t * t * t - 300.0 * t * t));
        let step = f / df;
        t -= step;
        if step.abs() < 1e-12 {
            break;
        }
    }
    t + ZERO_C
}

/// A row whose slot names are not on the bus.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("map row {row} ({from} -> {to}): the bus has no slot {missing:?}")]
pub struct UnknownSlot {
    /// The row's position in the table, from 0.
    pub row: usize,
    pub from: String,
    pub to: String,
    pub missing: String,
}

struct Resolved {
    from: SlotId,
    to: SlotId,
    via: Transform,
    /// One more than the source's version when the row last wrote; 0 before
    /// it ever has.
    seen: AtomicU64,
}

/// Rows resolved against one bus, ready to run as a driver or a scaling
/// table.
pub struct Map {
    rows: Vec<Resolved>,
}

impl std::fmt::Debug for Map {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Map")
            .field("rows", &self.rows.len())
            .finish()
    }
}

impl Map {
    /// Resolves every row's slot names once. The first row naming a slot
    /// the bus does not have is refused, by its position and the name.
    pub fn resolve(bus: &Bus, rows: &[Row]) -> Result<Map, UnknownSlot> {
        let rows = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let find = |name: &str| {
                    bus.slot(name).ok_or_else(|| UnknownSlot {
                        row: i,
                        from: r.from.clone(),
                        to: r.to.clone(),
                        missing: name.to_owned(),
                    })
                };
                Ok(Resolved {
                    from: find(&r.from)?,
                    to: find(&r.to)?,
                    via: r.via.clone(),
                    seen: AtomicU64::new(0),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Map { rows })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Applies every row in order: reads `from`, transforms it and writes
    /// `to` as `by`. A row whose source has not been written since this map
    /// last ran it writes nothing, so its destination keeps saying who last
    /// changed it and when; a destination someone else wrote in between
    /// keeps their value until the source changes. A row reads what earlier
    /// rows of the same run wrote. Returns how many rows wrote.
    pub fn run(&self, by: &Participant) -> usize {
        let bus = by.bus();
        let mut wrote = 0;
        for r in &self.rows {
            let s = bus.read(r.from);
            if r.seen.load(Relaxed) == s.version + 1 {
                continue;
            }
            by.write(r.to, r.via.apply(s.value));
            r.seen.store(s.version + 1, Relaxed);
            wrote += 1;
        }
        wrote
    }
}
