//! Slot names by pattern: which slots an operator may write, and which a
//! recorder logs as commands.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A slot name pattern in which `*` stands for any run of characters,
/// including none: `sig/*.set` is every signal's setpoint, `world/*` the whole
/// section, `sim/run` that one slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pattern(pub String);

impl Pattern {
    pub fn new(text: impl Into<String>) -> Pattern {
        Pattern(text.into())
    }

    /// The commands an operator gives: every signal's `.set`, everything done
    /// by hand under `world/`, every control loop's setpoint and enable, and
    /// the simulation's run and pace.
    pub fn commands() -> Vec<Pattern> {
        [
            "sig/*.set",
            "world/*",
            "ctl/*.setpoint",
            "ctl/*.enable",
            "sim/run",
            "sim/pace",
        ]
        .into_iter()
        .map(Pattern::new)
        .collect()
    }

    pub fn matches(&self, name: &str) -> bool {
        let mut parts = self.0.split('*');
        let first = parts.next().unwrap_or("");
        let Some(mut rest) = name.strip_prefix(first) else {
            return false;
        };
        let parts: Vec<&str> = parts.collect();
        let Some((last, middle)) = parts.split_last() else {
            return rest.is_empty();
        };
        for part in middle {
            match rest.find(part) {
                Some(i) => rest = &rest[i + part.len()..],
                None => return false,
            }
        }
        rest.len() >= last.len() && rest.ends_with(last)
    }

    /// Whether any of `patterns` matches `name`.
    pub fn any(patterns: &[Pattern], name: &str) -> bool {
        patterns.iter().any(|p| p.matches(name))
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    #[test]
    fn a_star_stands_for_any_run_of_characters() {
        let set = Pattern::new("sig/*.set");
        assert!(set.matches("sig/FV-101.set"));
        assert!(set.matches("sig/.set"));
        assert!(!set.matches("sig/FV-101.actual"));
        assert!(!set.matches("ch/FV-101.set"));
        assert!(!set.matches("sig/FV-101.set.x"));
        assert!(Pattern::new("world/*").matches("world/HV-103.pos"));
        assert!(Pattern::new("sim/run").matches("sim/run"));
        assert!(!Pattern::new("sim/run").matches("sim/runs"));
        assert!(Pattern::new("a*b*c").matches("aXbYc"));
        assert!(!Pattern::new("a*bc*c").matches("abc"));
    }
}
