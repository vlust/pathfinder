//! The words each domain has for its things, from the one table in the
//! standard library, `std/domains.json`.
//!
//! A port, a net and what builds a connection are the same records in every
//! domain; only what a reader calls them differs. Electrical calls a port a
//! pin and what builds a connection a conductor; fluidic calls a net a line
//! and what builds a connection a pipe. A domain the table does not name
//! says port and net, and names nothing that builds a connection. A heading,
//! a report or an error that names a domain's thing asks here; a new domain
//! is one more row of the table. The kernel does not read it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// What one domain calls its things.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Words {
    /// The domain's name as a reader sees it: `Electrical`.
    pub name: String,
    /// A port: `pin`.
    pub port: String,
    /// A net: `line`.
    pub net: String,
    /// What builds a connection: `conductor`. None where the domain names none.
    pub built: Option<String>,
}

impl Words {
    /// What builds a connection, or the general word where the domain names none.
    pub fn built(&self) -> &str {
        self.built.as_deref().unwrap_or("connection")
    }
}

/// The table as written.
const TABLE: &str = include_str!("../../../std/domains.json");

#[derive(Deserialize)]
struct Row {
    name: Option<String>,
    port: Option<String>,
    net: Option<String>,
    built: Option<String>,
}

fn table() -> &'static BTreeMap<String, Row> {
    static ROWS: OnceLock<BTreeMap<String, Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str(TABLE).expect("std/domains.json is the table of words")
    })
}

/// What a domain calls its things. A domain the table does not name, or a
/// word a row leaves out, takes the general word: port, net.
pub fn words(domain: &str) -> Words {
    let row = table().get(domain);
    let first = domain
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    Words {
        name: (row.and_then(|r| r.name.clone()))
            .unwrap_or_else(|| first + domain.get(1..).unwrap_or("")),
        port: (row.and_then(|r| r.port.clone())).unwrap_or_else(|| "port".into()),
        net: (row.and_then(|r| r.net.clone())).unwrap_or_else(|| "net".into()),
        built: row.and_then(|r| r.built.clone()),
    }
}

/// The table as JSON, for whoever hands it on: the evaluator to the
/// standard library, the build to the viewer.
pub fn table_json() -> &'static str {
    TABLE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_domain_names_its_own_things() {
        let electrical = words("electrical");
        assert_eq!(
            (
                electrical.port.as_str(),
                electrical.net.as_str(),
                electrical.built()
            ),
            ("pin", "net", "conductor")
        );
        let fluidic = words("fluidic");
        assert_eq!(
            (fluidic.port.as_str(), fluidic.net.as_str(), fluidic.built()),
            ("port", "line", "pipe")
        );
        let network = words("network");
        assert_eq!(
            (network.port.as_str(), network.net.as_str(), network.built()),
            ("jack", "link", "cord")
        );
    }

    #[test]
    fn a_domain_the_table_does_not_name_says_port_and_net() {
        let thermal = words("thermal");
        assert_eq!(
            (thermal.port.as_str(), thermal.net.as_str()),
            ("port", "net")
        );
        assert_eq!(thermal.built, None);
        assert_eq!(thermal.name, "Thermal");
    }
}
