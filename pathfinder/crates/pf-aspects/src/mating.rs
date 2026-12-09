//! The `mating` aspect and the mated pairs derived from it. A component states
//! which of its ports are a mating face; two faces whose ports sit on the same
//! nets are a pair as wired. Nothing about a pair is authored, so a pair can
//! never disagree with the wiring it describes. Whether the two are a pair as
//! products (family, key, gender, correspondence) is a check, not a rule here.
use std::collections::BTreeMap;

use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum HousingRole {
    Plug,
    Receptacle,
}

/// A measured value in the unit it was supplied in. Units are never converted:
/// numerical equivalence between two units does not prove that a commercial
/// wire size is approved for a crimp contact specified in the other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    pub value: f64,
    pub unit: String,
}

/// One mating face of a component: the ports that meet another connector,
/// and what the product states about itself. Absence means unstated, never
/// "mates with anything".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "MatingFace")]
#[serde(deny_unknown_fields)]
pub struct Face {
    /// The component's own ports on this face, by name.
    pub ports: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gender: Option<Gender>,
    /// Circuit field to port designation, as allocated.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allocation: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub role: Option<HousingRole>,
    /// Polarisation variant. Two housings of one family in different keys do
    /// not mate, so this is part of the identity rather than a note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shell: Option<String>,
    /// The cavity layout two faces must share to mate, `11-35`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub arrangement: Option<String>,
    /// The housing's cavities, one per face port and in the same order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cavities: Vec<String>,
    /// Face identities, `family/role/key`, this housing is stated to mate.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mates_with: Vec<String>,
    /// This housing's cavity to the mating housing's cavity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub correspondence: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
}

impl Face {
    /// Family, role and key together: what a compatible housing has to name.
    pub fn id(&self) -> Option<String> {
        let role = match self.role? {
            HousingRole::Plug => "plug",
            HousingRole::Receptacle => "receptacle",
        };
        Some(format!(
            "{}/{role}/{}",
            self.family.as_deref()?,
            self.key.as_deref().unwrap_or("-")
        ))
    }

    fn check(&self) -> Result<(), String> {
        if self.ports.is_empty() {
            return Err("a mating face names at least one port".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        if let Some(pin) = self.ports.iter().find(|pin| !seen.insert(pin.as_str())) {
            return Err(format!("port {pin} is on the face twice"));
        }
        if self.cavities.is_empty() {
            let named = self.correspondence.keys().next();
            return named.map_or(Ok(()), |cavity| {
                Err(format!(
                    "cavity {cavity} is named, but the face lists no cavities"
                ))
            });
        }
        if self.cavities.len() != self.ports.len() {
            return Err(format!(
                "{} cavities for {} face ports; a face has one cavity per port, in order",
                self.cavities.len(),
                self.ports.len()
            ));
        }
        let unknown = (self.correspondence.keys()).find(|cavity| !self.cavities.contains(cavity));
        unknown.map_or(Ok(()), |cavity| {
            Err(format!(
                "cavity {cavity} is named, but the housing does not have it"
            ))
        })
    }
}

/// The `mating` aspect. Written with one face as `{"face": [ports], ...}` and
/// with several, a bulkhead connector's two sides, as `{"faces": [{"ports":
/// [ports], ...}, ...]}`.
// It is read by hand, not by serde, so its two written forms are stated here.
#[derive(Debug, Clone, Default, PartialEq, ts_rs::TS)]
#[ts(
    type = "{ faces: Array<MatingFace> } | (Omit<MatingFace, \"ports\"> & { face: Array<string> })"
)]
pub struct Mating {
    pub faces: Vec<Face>,
}

impl TryFrom<&Value> for Mating {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        let fail = |message: String| AspectError::new("mating", message);
        let record = value
            .as_object()
            .ok_or_else(|| fail("expected a record".into()))?;
        let faces = if let Some(faces) = record.get("faces") {
            if record.len() != 1 {
                return Err(fail(
                    "`faces` is the only field when a component has several".into(),
                ));
            }
            Vec::<Face>::deserialize(faces).map_err(|error| fail(error.to_string()))?
        } else {
            let mut one = record.clone();
            let ports = one
                .remove("face")
                .ok_or_else(|| fail("a mating aspect needs `face`, the ports that mate".into()))?;
            one.insert("ports".into(), ports);
            vec![Face::deserialize(Value::Object(one)).map_err(|error| fail(error.to_string()))?]
        };
        for face in &faces {
            face.check().map_err(fail)?;
        }
        Ok(Self { faces })
    }
}

/// Two components with a mating face each on the same nets: derived from the
/// design, never authored. `connectors` are the component paths, sorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Mate {
    pub id: String,
    pub connectors: Vec<String>,
    pub nets: Vec<String>,
    /// Each connector's face ports, in the order of `connectors`.
    pub faces: Vec<Vec<String>>,
    /// Each cavity of the first face and the one it meets on the second,
    /// as ports, by position: spare cavities too.
    #[serde(default)]
    pub pairs: Vec<[String; 2]>,
}

/// Mated pairs: two mating faces of different components whose ports share
/// module nets. Which cavity meets which is the faces' correspondence, by
/// position: every pair is recorded, a spare cavity's too, so a pinout table
/// reads each cavity and the one it meets. Faces that state no
/// correspondence pair the ports that share a net. A net on the faces of
/// three or more components is a junction no mate decides, and makes none.
pub fn mates(design: &Design) -> Result<Vec<Mate>, AspectError> {
    let nets: BTreeMap<&str, &str> = design
        .ports
        .iter()
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    let mut faces: Vec<(&str, Face, Vec<String>)> = vec![];
    for instance in &design.instances {
        let Some(mating) = aspect::<Mating>(instance, "mating")? else {
            continue;
        };
        if instance.kind != pf_ir::InstanceKind::Component {
            return Err(AspectError::new(
                format!("{}: mating", instance.path),
                "a mating face belongs to a component",
            ));
        }
        for face in mating.faces {
            let ports: Vec<String> = face
                .ports
                .iter()
                .map(|pin| format!("{}:{pin}", instance.path))
                .collect();
            if let Some(port) = ports.iter().find(|p| !nets.contains_key(p.as_str())) {
                return Err(AspectError::new(
                    format!("{}: mating", instance.path),
                    format!("the face names {port}, which the component does not have"),
                ));
            }
            faces.push((&instance.path, face, ports));
        }
    }
    // The faces each net reaches; a net on two faces of two components is
    // one they share.
    let mut reached: BTreeMap<&str, std::collections::BTreeSet<usize>> = BTreeMap::new();
    for (k, (_, _, ports)) in faces.iter().enumerate() {
        for port in ports {
            reached.entry(nets[port.as_str()]).or_default().insert(k);
        }
    }
    let mut shared: BTreeMap<(usize, usize), Vec<&str>> = BTreeMap::new();
    for (net, at) in &reached {
        if let [i, j] = at.iter().copied().collect::<Vec<_>>()[..] {
            if faces[i].0 != faces[j].0 {
                let key = if faces[i].0 <= faces[j].0 {
                    (i, j)
                } else {
                    (j, i)
                };
                shared.entry(key).or_default().push(net);
            }
        }
    }
    let mut mates: Vec<Mate> = vec![];
    for ((i, j), on) in shared {
        let ((a, fa, pa), (b, fb, pb)) = (&faces[i], &faces[j]);
        // By position where the first face states the cavity it meets; else
        // the port of the second face on the same net.
        let pairs: Vec<[String; 2]> = (pa.iter().enumerate())
            .filter_map(|(n, p)| {
                let stated = (fa.cavities.get(n))
                    .and_then(|cavity| fa.correspondence.get(cavity))
                    .and_then(|other| fb.cavities.iter().position(|c| c == other));
                let q = match stated {
                    Some(m) => pb.get(m)?,
                    None => pb.iter().find(|q| nets[q.as_str()] == nets[p.as_str()])?,
                };
                Some([p.clone(), q.clone()])
            })
            .collect();
        // The nets the mate carries: those both ports of a pair sit on.
        let mut on: Vec<String> = (pairs.iter())
            .filter(|[p, q]| nets[p.as_str()] == nets[q.as_str()])
            .map(|[p, _]| nets[p.as_str()].to_owned())
            .chain(on.into_iter().map(str::to_owned))
            .collect();
        on.sort();
        on.dedup();
        mates.push(Mate {
            id: format!("mate:{a}+{b}"),
            connectors: vec![(*a).to_owned(), (*b).to_owned()],
            nets: on,
            faces: vec![pa.clone(), pb.clone()],
            pairs,
        });
    }
    mates.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(mates)
}

/// The tool mate connections are derived by.
pub const MATING: &str = "mating";

/// One connection built by `mate` per pair of mated ports: the ports of two
/// mated faces that are on one net. Owned by the lowest module that holds
/// both connectors, named after the first port, and derived, so a build
/// makes them again from the faces.
pub fn mate_connections(design: &Design, mates: &[Mate]) -> Vec<pf_ir::Connection> {
    let net_of: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    let index = design.index();
    let mut out = vec![];
    for mate in mates {
        let [first, second] = &mate.faces[..] else {
            continue;
        };
        let (a, b) = (&mate.connectors[0], &mate.connectors[1]);
        // The lowest module holding both connectors.
        let mut owner = index.instance(a).and_then(|i| i.parent.clone());
        while let Some(path) = owner.clone() {
            if pf_ir::within(b, &path) {
                break;
            }
            owner = index.instance(&path).and_then(|i| i.parent.clone());
        }
        let Some(owner) = owner else { continue };
        for port in first {
            let Some(net) = net_of.get(port.as_str()) else {
                continue;
            };
            let Some(other) = second.iter().find(|p| net_of.get(p.as_str()) == Some(net)) else {
                continue;
            };
            let relative = port
                .strip_prefix(&format!("{owner}/"))
                .unwrap_or(port)
                .replace(':', "/");
            let name = std::iter::once("mate".to_owned())
                .chain(relative.split('/').map(pf_ir::escape))
                .collect::<Vec<_>>()
                .join(".");
            let mut connection = pf_ir::Connection::new(
                &owner,
                &name,
                net,
                "mate",
                pf_ir::End::Port(port.clone()),
                pf_ir::End::Port(other.clone()),
            );
            connection.origin = Some(pf_ir::Provenance::Derived {
                tool: MATING.into(),
            });
            out.push(connection);
        }
    }
    out
}
