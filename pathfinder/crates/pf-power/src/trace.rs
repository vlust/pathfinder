//! Cut only declared series boundaries, leaving passive bridges, mating
//! faces and module io joined. A supply, contact or switch drives one node.
//! Never apportion demand between parallel drivers or walk a cycle twice.
use super::*;

struct Driver {
    kind: &'static str,
    out: String,
    feed: Option<String>,
    ret: Option<String>,
    limit: Option<f64>,
    detail: String,
}

struct Load {
    pin: String,
    ret: Option<String>,
    demand: Demand,
}

struct Bank {
    feed: String,
    outputs: Vec<String>,
    limit: f64,
    at: Option<f64>,
}

#[derive(Default)]
struct Circuit {
    drivers: BTreeMap<String, Driver>,
    loads: Vec<Load>,
    returns: Vec<(String, String)>,
    banks: Vec<Bank>,
    pins: BTreeSet<String>,
    cuts: BTreeSet<String>,
    optional: BTreeSet<String>,
    limits: BTreeMap<String, f64>,
}

impl Circuit {
    fn drive(&mut self, driver: Driver) -> Result<(), AspectError> {
        let id = driver.out.clone();
        if self.drivers.insert(id.clone(), driver).is_some() {
            return Err(AspectError::new(
                id,
                "two power declarations drive the same pin",
            ));
        }
        Ok(())
    }

    fn collect(
        facts: &Facts,
        mut links: BTreeMap<String, Cartridge>,
        mut buses: BTreeMap<String, Demand>,
    ) -> Result<Self, AspectError> {
        let mut c = Self::default();
        for (path, list) in facts {
            for fact in list {
                let mut id = |pin: &str| {
                    let p = format!("{path}:{pin}");
                    c.pins.insert(p.clone());
                    p
                };
                match fact {
                    Fact::Consumer {
                        pin,
                        ret,
                        ma,
                        typical,
                        optional,
                    } => {
                        let pin = id(pin);
                        if *optional {
                            c.optional.insert(pin.clone());
                        }
                        let mut demand = Demand::default();
                        demand.add(&pin, *ma, *typical);
                        c.loads.push(Load {
                            pin,
                            ret: Some(id(ret)),
                            demand,
                        });
                    }
                    Fact::RailSupply { pin, ret, .. } => {
                        let pin = id(pin);
                        let mut demand = buses
                            .remove(&pin)
                            .ok_or_else(|| AspectError::new(&pin, "duplicate rail supply"))?;
                        demand.subjects.insert(pin.clone());
                        c.loads.push(Load {
                            pin,
                            ret: Some(id(ret)),
                            demand,
                        });
                    }
                    Fact::RailLoad { .. } | Fact::RailEnd { .. } => {}
                    Fact::Return { pin, ret } => c.returns.push((id(pin), id(ret))),
                    Fact::Source { pin, ret, limit } => {
                        let driver = Driver {
                            kind: "source",
                            out: id(pin),
                            feed: None,
                            ret: Some(id(ret)),
                            limit: Some(*limit),
                            detail: String::new(),
                        };
                        c.drive(driver)?;
                    }
                    Fact::FuseLimit { pin, maximum } => {
                        tighten(&mut c.limits, format!("{path}:{pin}"), *maximum);
                    }
                    Fact::Fuse { feed, out } => {
                        let (limit, detail) = links.remove(*path).map_or(
                            (None, "missing fuse cartridge and current rating".into()),
                            |link| (Some(link.limit), link.part),
                        );
                        let driver = Driver {
                            kind: "fuse",
                            out: id(out),
                            feed: Some(id(feed)),
                            ret: None,
                            limit,
                            detail,
                        };
                        c.drive(driver)?;
                    }
                    Fact::Contact { feed, out, limit } => {
                        let driver = Driver {
                            kind: "contact",
                            out: id(out),
                            feed: Some(id(feed)),
                            ret: None,
                            limit: Some(*limit),
                            detail: String::new(),
                        };
                        c.cuts.insert(driver.out.clone());
                        c.drive(driver)?;
                    }
                    Fact::Outputs {
                        feed,
                        ret,
                        pins,
                        each,
                        total,
                        at,
                    } => {
                        let feed = id(feed);
                        let ret = id(ret);
                        let outputs: Vec<_> = pins.iter().map(|p| id(p)).collect();
                        for out in &outputs {
                            c.drive(Driver {
                                kind: "output",
                                out: out.clone(),
                                feed: Some(feed.clone()),
                                ret: Some(ret.clone()),
                                limit: Some(*each),
                                detail: String::new(),
                            })?;
                        }
                        if let Some(limit) = total {
                            c.banks.push(Bank {
                                feed,
                                outputs,
                                limit: *limit,
                                at: *at,
                            });
                        }
                    }
                }
            }
        }
        if let Some(holder) = links.keys().next() {
            return Err(AspectError::new(
                holder,
                "Cartridge must refer to a declared FuseHolder",
            ));
        }
        Ok(c)
    }
}

struct Network<'a> {
    at: BTreeMap<&'a str, usize>,
    drivers: BTreeMap<usize, Vec<&'a Driver>>,
    branches: BTreeMap<usize, Vec<usize>>,
    returns: BTreeMap<usize, Vec<usize>>,
    loads: BTreeMap<usize, Vec<&'a Load>>,
}

impl Network<'_> {
    // Follow the unique positive path back to a source. Each switching
    // stage's reference and the consumer's return must reach its negative.
    fn supply(&self, driver: &Driver, draw: &mut Demand) -> Option<usize> {
        let mut node = self.at[driver.out.as_str()];
        let mut seen = BTreeSet::new();
        let mut refs = vec![];
        loop {
            if !seen.insert(node) {
                draw.issues
                    .insert(format!("cyclic supply at {}", driver.out));
                return None;
            }
            let Some([one]) = self.drivers.get(&node).map(Vec::as_slice) else {
                draw.issues
                    .insert(format!("no unique source for {}", driver.out));
                return None;
            };
            if one.out != driver.out {
                draw.upstream.push(one.out.clone());
            }
            draw.subjects.insert(one.out.clone());
            if let Some(feed) = &one.feed {
                draw.subjects.insert(feed.clone());
                if let Some(ret) = &one.ret {
                    refs.push(ret);
                }
                node = self.at[feed.as_str()];
            } else {
                let ret = one.ret.as_ref()?;
                let ground = self.at[ret.as_str()];
                draw.subjects.insert(ret.clone());
                if ground == node || self.drivers.contains_key(&ground) {
                    draw.issues.insert(format!("driven return {ret}"));
                    return None;
                }
                for pin in refs {
                    self.check_return(pin, ground, draw);
                }
                return Some(ground);
            }
        }
    }

    fn check_return(&self, pin: &str, ground: usize, draw: &mut Demand) {
        let mut node = self.at[pin];
        let mut visited = BTreeSet::new();
        draw.subjects.insert(pin.into());
        while node != ground {
            if self.drivers.contains_key(&node) || !visited.insert(node) {
                break;
            }
            let Some([next]) = self.returns.get(&node).map(Vec::as_slice) else {
                break;
            };
            node = *next;
        }
        if node != ground {
            draw.issues.insert(format!("unresolved return at {pin}"));
        }
    }

    fn downstream(&self, driver: &Driver) -> Demand {
        let mut draw = Demand::default();
        let ground = self.supply(driver, &mut draw);
        let mut visited = BTreeSet::new();
        let mut pending = vec![self.at[driver.out.as_str()]];
        while let Some(node) = pending.pop() {
            let drivers = &self.drivers[&node];
            if drivers.len() != 1 || !visited.insert(node) {
                draw.issues
                    .insert(format!("ambiguous or cyclic feed at {}", drivers[0].out));
                continue;
            }
            let stage = drivers[0];
            draw.subjects.insert(stage.out.clone());
            if let (Some(pin), Some(gnd)) = (&stage.ret, ground) {
                self.check_return(pin, gnd, &mut draw);
            }
            for load in self.loads.get(&node).into_iter().flatten() {
                draw.merge(&load.demand);
                if let (Some(pin), Some(gnd)) = (&load.ret, ground) {
                    self.check_return(pin, gnd, &mut draw);
                }
            }
            pending.extend(self.branches.get(&node).into_iter().flatten());
        }
        draw
    }
}

pub(super) fn check(
    design: &Design,
    facts: &Facts,
    links: BTreeMap<String, Cartridge>,
    buses: BTreeMap<String, Demand>,
    report: &mut Report,
) -> Result<(), AspectError> {
    let mut c = Circuit::collect(facts, links, buses)?;
    let nodes = design
        .nodes_through(|net, p| {
            !c.cuts.contains(p) || !report.index.is(&net.owner, pf_ir::InstanceKind::Component)
        })
        .map_err(|e| AspectError::new("power", e))?;
    let at: BTreeMap<_, _> = nodes
        .iter()
        .enumerate()
        .flat_map(|(i, n)| n.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    for pin in &c.pins {
        if !at.contains_key(pin.as_str()) {
            return Err(AspectError::new(
                pin,
                "unknown physical pin in power declaration",
            ));
        }
    }
    let mut net = Network {
        at,
        drivers: BTreeMap::new(),
        branches: BTreeMap::new(),
        returns: BTreeMap::new(),
        loads: BTreeMap::new(),
    };
    for driver in c.drivers.values() {
        let node = net.at[driver.out.as_str()];
        net.drivers.entry(node).or_default().push(driver);
        if let Some(feed) = &driver.feed {
            net.branches
                .entry(net.at[feed.as_str()])
                .or_default()
                .push(node);
        }
    }
    for (pin, ret) in &c.returns {
        net.returns
            .entry(net.at[pin.as_str()])
            .or_default()
            .push(net.at[ret.as_str()]);
    }
    // A terminal or a cord simply carries current through its internal
    // nets. An unmodelled endpoint on a driven node could consume current.
    let bridged: BTreeSet<_> = design
        .nets
        .iter()
        .filter(|n| n.ports.len() > 1 && report.index.is(&n.owner, pf_ir::InstanceKind::Component))
        .flat_map(|n| &n.ports)
        .collect();
    for &node in net.drivers.keys() {
        for pin in &nodes[node].ports {
            if !c.pins.contains(pin) && !bridged.contains(pin) {
                let mut demand = Demand::default();
                demand.add(pin, None, false);
                c.loads.push(Load {
                    pin: pin.clone(),
                    ret: None,
                    demand,
                });
            }
        }
    }
    check_fuses(design, &nodes, &net, c.limits, report)?;
    for load in &mut c.loads {
        let node = net.at[load.pin.as_str()];
        if c.optional.contains(&load.pin) && nodes[node].ports.len() == 1 {
            continue;
        }
        if !net.drivers.contains_key(&node) {
            report.findings.push(Finding::new(
                &report.index,
                "power-path",
                &load.pin,
                Outcome::Insufficient,
                vec![load.pin.clone()],
                format!("{} has no declared DC feed", load.pin),
            ));
        }
        let mut input = Demand::default();
        if let Some([driver]) = net.drivers.get(&node).map(Vec::as_slice) {
            input.upstream.push(driver.out.clone());
            if let (Some(ground), Some(ret)) = (net.supply(driver, &mut input), &load.ret) {
                net.check_return(ret, ground, &mut input);
            }
        } else {
            input.issues.insert("no unique upstream supply".into());
        }
        // Preserve the connected subtotal, but only a confirmed path can
        // contribute to the minimum load used to prove an overload.
        if !input.issues.is_empty() {
            load.demand.unresolved = load.demand.stated;
        }
        input.merge(&load.demand);
        report.record("consumer", &load.pin, None, input, "");
        net.loads.entry(node).or_default().push(load);
    }
    let mut channels = BTreeMap::new();
    for driver in c.drivers.values() {
        let node = net.at[driver.out.as_str()];
        if driver.kind == "output"
            && !net.loads.contains_key(&node)
            && !net.branches.contains_key(&node)
            && net.drivers[&node].len() == 1
        {
            continue;
        }
        let draw = net.downstream(driver);
        if driver.kind == "output" {
            channels.insert(&driver.out, draw.clone());
        }
        report.record(driver.kind, &driver.out, driver.limit, draw, &driver.detail);
    }
    for bank in &c.banks {
        let mut draw = Demand::default();
        for out in &bank.outputs {
            if let Some(load) = channels.get(out) {
                draw.upstream.clone_from(&load.upstream);
                draw.merge(load);
            }
        }
        if draw.subjects.is_empty() {
            continue;
        }
        let mut detail = String::new();
        let mut limit = Some(bank.limit);
        if let Some(t) = bank.at {
            detail = format!("at {t} °C");
            if report.study.ambient != Some(t) {
                detail = format!("{} at {t} °C", ma(bank.limit));
                limit = None;
                draw.issues.insert("no rating at study ambient".into());
            }
        }
        report.record("bank", &bank.feed, limit, draw, &detail);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FuseLimit {
    at: String,
    maximum: f64,
}

fn tighten(limits: &mut BTreeMap<String, f64>, at: String, maximum: f64) {
    limits
        .entry(at)
        .and_modify(|v| *v = v.min(maximum))
        .or_insert(maximum);
}

/// A fuse ceiling is an independent requirement. A light load cannot
/// justify an oversized fuse. Stop at an electronic output, whose upstream
/// protection cannot be assumed to protect the switched conductor.
fn check_fuses(
    design: &Design,
    nodes: &[pf_ir::Node],
    net: &Network,
    mut limits: BTreeMap<String, f64>,
    report: &mut Report,
) -> Result<(), AspectError> {
    for part in &design.instances {
        for limit in read::<Vec<FuseLimit>>(part, "pf.fuse-limits")?.unwrap_or_default() {
            tighten(&mut limits, limit.at, limit.maximum);
        }
    }
    for (at, maximum) in limits {
        let mut node = net
            .at
            .get(at.as_str())
            .copied()
            .or_else(|| {
                let wire = design
                    .connections
                    .iter()
                    .find(|c| c.id == at && c.by == "conductor")?;
                nodes.iter().position(|n| n.nets.contains(&wire.net))
            })
            .ok_or_else(|| AspectError::new(&at, "fuse limit needs a terminal or conductor"))?;
        let mut subjects = vec![at.clone()];
        let mut cause = None;
        let mut seen = BTreeSet::new();
        let (outcome, reason) = loop {
            let Some([driver]) = net.drivers.get(&node).map(Vec::as_slice) else {
                break (Outcome::Insufficient, "no unique upstream feed".to_string());
            };
            if !seen.insert(node) {
                break (Outcome::Insufficient, "cyclic feed".to_string());
            }
            subjects.push(driver.out.clone());
            match driver.kind {
                "fuse" => {
                    let Some(rating) = driver.limit else {
                        cause = Some(format!("cartridge:{}", driver.out));
                        break (
                            Outcome::Insufficient,
                            format!("{} has no stated cartridge", driver.out),
                        );
                    };
                    let result = if rating > maximum {
                        Outcome::Fail
                    } else {
                        Outcome::Pass
                    };
                    break (
                        result,
                        format!("{} {} rated {}", driver.out, driver.detail, ma(rating)),
                    );
                }
                "contact" => node = net.at[driver.feed.as_deref().expect("a contact has a feed")],
                "source" => {
                    break (
                        Outcome::Fail,
                        format!("no fuse before source {}", driver.out),
                    )
                }
                _ => {
                    break (
                        Outcome::Insufficient,
                        format!("cannot infer protection across {}", driver.out),
                    )
                }
            }
        };
        let mut finding = Finding::new(
            &report.index,
            "power-fuse-limit",
            &at,
            outcome,
            subjects,
            format!(
                "{at} requires a nominal fuse rating of at most {}, {reason}",
                ma(maximum)
            ),
        );
        finding.cause = cause;
        report.findings.push(finding);
    }
    Ok(())
}
