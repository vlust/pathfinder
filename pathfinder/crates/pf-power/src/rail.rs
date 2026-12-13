//! The backplane is a separate current domain. Only the supply's input
//! characteristic converts its demand to current on the upstream DC feed.
use super::*;

pub(super) fn loads(
    facts: &Facts,
    rows: &[Vec<String>],
    report: &mut Report,
) -> BTreeMap<String, Demand> {
    let mut inputs = BTreeMap::new();
    let mut supplied = BTreeSet::new();
    for (&path, list) in facts {
        for fact in list {
            let Fact::RailSupply {
                bus,
                pin,
                idle,
                ratio,
                limits,
                max_passive,
                ..
            } = fact
            else {
                continue;
            };
            let mut draw = Demand::default();
            let after = rows
                .iter()
                .find_map(|row| row.iter().position(|p| p == path).map(|i| &row[i + 1..]));
            let mut ended = false;
            let mut passive_run = vec![];
            for next in after.unwrap_or_default() {
                let member = facts.get(next.as_str()).and_then(|fs| {
                    fs.iter().find(|f| match f {
                        Fact::RailLoad { bus: b, .. }
                        | Fact::RailEnd { bus: b }
                        | Fact::RailSupply { bus: b, .. } => b == bus,
                        _ => false,
                    })
                });
                match member {
                    Some(Fact::RailLoad {
                        ma,
                        typical,
                        passive,
                        ..
                    }) => {
                        if *passive {
                            passive_run.push(next.clone());
                            let count = passive_run.len();
                            if let Some(max) = max_passive.filter(|max| count > *max) {
                                let message = format!("{path} permits {max} consecutive passive {bus} terminals, found {count} through {next}");
                                report.findings.push(Finding::new(
                                    &report.index,
                                    "power-bus-spacing",
                                    next,
                                    Outcome::Fail,
                                    passive_run.clone(),
                                    message,
                                ));
                            }
                        } else {
                            passive_run.clear();
                        }
                        supplied.insert(next.as_str());
                        draw.add(next, *ma, *typical);
                        let mut member = Demand::default();
                        member.upstream.push(path.into());
                        member.add(next, *ma, *typical);
                        report.record("bus-load", next, None, member, bus);
                    }
                    Some(_) => {
                        ended = true;
                        break;
                    }
                    None => {
                        draw.issues
                            .insert(format!("unrecognised {bus} member {next}"));
                        break;
                    }
                }
            }
            if !ended {
                draw.issues
                    .insert(format!("incomplete {bus} row at {path}"));
            }
            let limit = report.study.ambient.and_then(|t| {
                limits
                    .iter()
                    .find(|[lo, hi, _]| *lo <= t && t <= *hi)
                    .map(|band| band[2])
            });
            let detail = match (report.study.ambient, limit) {
                (Some(t), Some(_)) => format!("{bus} at {t} °C"),
                _ => format!("{bus} needs a rated ambient"),
            };
            report.record("bus", path, limit, draw.clone(), &detail);
            draw.stated = idle + draw.stated * ratio;
            draw.estimated *= ratio;
            inputs.insert(format!("{path}:{pin}"), draw);
        }
    }
    for (&path, list) in facts {
        if supplied.contains(path) {
            continue;
        }
        for fact in list {
            if let Fact::RailLoad { bus, .. } = fact {
                report.findings.push(Finding::new(
                    &report.index,
                    "power-bus",
                    path,
                    Outcome::Insufficient,
                    vec![path.into()],
                    format!("{path} has no contiguous {bus} supply"),
                ));
            }
        }
    }
    inputs
}
