//! Ethernet: what a jack is, what a cord is, and whether a cord goes
//! between two jacks.
//!
//! A jack is a network port of a type, stated in its record's port table
//! (`std/network.star`'s `Jack`); a cord is a connection `by = "cord"`
//! whose type's record says its plugs, its category and the lengths it is
//! sold in. A plug mates a jack of its own face; a cord's category carries
//! the speed of the slower of its jacks; a cord is bought in one of its
//! lengths, the shortest that covers the run where the layout gives it.

use pf_ir::{Connection, Design};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::AspectError;

/// What builds a link.
pub const CORD: &str = "cord";

/// A jack's or a plug's face: the family, and its coding where the family
/// has several.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkFace {
    /// How it is called: `RJ45`, `M12 D-coded`.
    pub name: String,
    /// `8P8C`, `M12`.
    pub family: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub standard: Option<String>,
}

impl NetworkFace {
    /// A plug of this face goes into a jack of `other`'s.
    pub fn mates(&self, other: &NetworkFace) -> bool {
        self.family == other.family && self.key == other.key
    }
}

/// An Ethernet physical layer: `100BASE-TX`, 100 Mbit/s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speed {
    pub name: String,
    pub mbit: u32,
}

/// One network port of a type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jack {
    pub face: NetworkFace,
    #[serde(default)]
    pub speed: Option<Speed>,
    /// Whether its shell takes a screen; none where its source does not say.
    #[serde(default)]
    pub shielded: Option<bool>,
}

/// What a category of cable carries over a cord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    pub mbit: u32,
    #[serde(default)]
    pub note: Option<String>,
}

/// A length a cord is sold in, and the part it is bought as.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sold {
    pub length: crate::Quantity,
    pub part: Value,
}

/// A cord type: its plugs, end a's first, what it is made to, and the
/// lengths it is sold in, shortest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cord {
    pub ends: Vec<NetworkFace>,
    pub category: Category,
    #[serde(default)]
    pub shielded: bool,
    pub sold: Vec<Sold>,
}

fn millimetres(quantity: &crate::Quantity) -> Option<f64> {
    (quantity.unit == "mm").then_some(quantity.value)
}

impl Cord {
    /// The cord record of a type in the design's types table, where it is
    /// one.
    pub fn of_type(design: &Design, ty: &str) -> Result<Option<Cord>, AspectError> {
        let Some(record) = design.types.get(ty).and_then(|r| r.get("cord")) else {
            return Ok(None);
        };
        Cord::deserialize(record)
            .map(Some)
            .map_err(|error| AspectError::new(format!("type {ty}: cord"), error))
    }

    /// The cord a connection is, read from its type.
    pub fn of(design: &Design, connection: &Connection) -> Result<Option<Cord>, AspectError> {
        match (connection.by.as_str(), connection.ty.as_deref()) {
            (CORD, Some(ty)) => Cord::of_type(design, ty),
            _ => Ok(None),
        }
    }

    /// The lengths it is sold in, in millimetres.
    pub fn lengths(&self) -> Vec<f64> {
        self.sold
            .iter()
            .filter_map(|s| millimetres(&s.length))
            .collect()
    }

    /// The shortest length sold that covers `run` millimetres, or none
    /// where the longest is short of it.
    pub fn bought(&self, run: f64) -> Option<f64> {
        let mut lengths = self.lengths();
        lengths.sort_by(f64::total_cmp);
        lengths.into_iter().find(|length| *length + 1e-6 >= run)
    }

    /// The part a cord of `length` millimetres is bought as.
    pub fn part(&self, length: f64) -> Option<&Value> {
        (self.sold.iter())
            .find(|s| millimetres(&s.length).is_some_and(|l| (l - length).abs() < 1e-6))
            .map(|s| &s.part)
    }

    /// Whether end `end`'s plug goes into `jack`, and why not.
    pub fn plugs(&self, end: usize, jack: &Jack) -> Result<(), String> {
        let plug = &self.ends[end];
        if plug.mates(&jack.face) {
            Ok(())
        } else {
            Err(format!(
                "its end {} is an {} plug, and the jack is an {} socket",
                ["a", "b"][end],
                plug.name,
                jack.face.name
            ))
        }
    }

    /// Whether its category carries the speed the slower of `jacks` runs.
    pub fn carries(&self, jacks: &[&Jack]) -> Result<(), String> {
        let slowest = (jacks.iter())
            .filter_map(|jack| jack.speed.as_ref())
            .min_by_key(|speed| speed.mbit);
        match slowest {
            Some(speed)
                if jacks.iter().all(|j| j.speed.is_some()) && speed.mbit > self.category.mbit =>
            {
                Err(format!(
                    "its jacks run {}, and a {} cord carries {} Mbit/s at most",
                    speed.name, self.category.name, self.category.mbit
                ))
            }
            _ => Ok(()),
        }
    }
}

/// The jack a type states for port `port`, where it is one.
pub fn jack(design: &Design, ty: &str, port: &str) -> Result<Option<Jack>, AspectError> {
    let Some(record) = (design.types.get(ty))
        .and_then(|r| r.get("ports"))
        .and_then(|ports| ports.get(port))
        .and_then(|p| p.get("jack"))
    else {
        return Ok(None);
    };
    Jack::deserialize(record)
        .map(Some)
        .map_err(|error| AspectError::new(format!("type {ty}: jack {port}"), error))
}

/// The part a connection is billed as: a cord of a length it is sold in
/// is the part of that length, and anything else its own `part`.
pub fn billed(design: &Design, connection: &Connection) -> Option<Value> {
    let length = (connection.attributes.get("length"))
        .and_then(|l| crate::Quantity::deserialize(l).ok())
        .and_then(|q| millimetres(&q));
    if let (Ok(Some(cord)), Some(length)) = (Cord::of(design, connection), length) {
        if let Some(part) = cord.part(length) {
            return Some(part.clone());
        }
    }
    connection.aspects.get("part").cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn face(name: &str, family: &str, key: Option<&str>) -> NetworkFace {
        NetworkFace {
            name: name.into(),
            family: family.into(),
            key: key.map(Into::into),
            standard: None,
        }
    }

    fn cord(ends: [NetworkFace; 2], mbit: u32, lengths: &[f64]) -> Cord {
        Cord {
            ends: ends.to_vec(),
            category: Category {
                name: "Cat.5e".into(),
                mbit,
                note: None,
            },
            shielded: true,
            sold: (lengths.iter())
                .map(|l| Sold {
                    length: crate::Quantity {
                        value: *l,
                        unit: "mm".into(),
                    },
                    part: json!({"mpn": format!("P-{l}")}),
                })
                .collect(),
        }
    }

    fn jack(face: NetworkFace, mbit: Option<u32>) -> Jack {
        Jack {
            face,
            speed: mbit.map(|mbit| Speed {
                name: format!("{mbit}"),
                mbit,
            }),
            shielded: Some(true),
        }
    }

    #[test]
    fn a_plug_mates_a_jack_of_its_own_face_and_coding() {
        let rj45 = face("RJ45", "8P8C", None);
        let m12d = face("M12 D-coded", "M12", Some("D"));
        let m12x = face("M12 X-coded", "M12", Some("X"));
        let one = cord([m12d.clone(), rj45.clone()], 1000, &[500.0]);
        assert!(one.plugs(0, &jack(m12d, None)).is_ok());
        assert!(one.plugs(1, &jack(rj45.clone(), None)).is_ok());
        let wrong = one.plugs(0, &jack(m12x, None)).unwrap_err();
        assert_eq!(
            wrong,
            "its end a is an M12 D-coded plug, and the jack is an M12 X-coded socket"
        );
        assert!(one.plugs(0, &jack(rj45, None)).is_err());
    }

    #[test]
    fn a_cord_is_bought_in_the_shortest_length_that_covers_the_run() {
        let one = cord(
            [face("RJ45", "8P8C", None), face("RJ45", "8P8C", None)],
            1000,
            &[2000.0, 500.0, 1000.0],
        );
        assert_eq!(one.bought(420.0), Some(500.0));
        assert_eq!(one.bought(1000.0), Some(1000.0));
        assert_eq!(one.bought(1000.4), Some(2000.0));
        assert_eq!(one.bought(2500.0), None);
        assert_eq!(one.part(1000.0), Some(&json!({"mpn": "P-1000"})));
    }

    #[test]
    fn a_cord_carries_the_slower_jacks_speed_or_says_it_cannot() {
        let rj45 = face("RJ45", "8P8C", None);
        let one = cord([rj45.clone(), rj45.clone()], 1000, &[500.0]);
        let gigabit = jack(rj45.clone(), Some(1000));
        let ten = jack(rj45.clone(), Some(10000));
        let unstated = jack(rj45, None);
        assert!(one.carries(&[&gigabit, &ten]).is_ok());
        assert!(one.carries(&[&ten, &unstated]).is_ok());
        assert_eq!(
            one.carries(&[&ten, &ten]).unwrap_err(),
            "its jacks run 10000, and a Cat.5e cord carries 1000 Mbit/s at most"
        );
    }
}
