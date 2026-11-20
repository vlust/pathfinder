//! The fold rule, one case at a time: what one run is on the interconnect
//! drawing.
use pf_system::{fold, Landing, Leg, Open};

fn port(on: &str, port: &str, end: &str) -> Landing {
    Landing {
        on: on.into(),
        connector: None,
        port: Some(format!("{on}/{port}")),
        plug: None,
        ends: vec![end.into()],
    }
}

fn connector(on: &str, housing: &str, ends: &[&str]) -> Landing {
    Landing {
        on: on.into(),
        connector: Some(format!("{on}/{housing}")),
        port: None,
        plug: None,
        ends: ends.iter().map(|e| e.to_string()).collect(),
    }
}

/// Each leg as where it is: `on`, `on connector` or `io`.
fn places(legs: &[Leg]) -> Vec<String> {
    (legs.iter())
        .map(|leg| match (&leg.on, &leg.connector, &leg.io) {
            (Some(on), Some(c), _) => format!("{on} {c}"),
            (Some(on), None, _) => on.clone(),
            (None, _, Some(io)) => format!("open {io}"),
            _ => unreachable!(),
        })
        .collect()
}

#[test]
fn a_cable_of_several_conductors_is_one_line() {
    // Four conductors, each landing on a terminal at each end.
    let mut lands = vec![];
    for n in 1..=4 {
        lands.push(port("p/JB", &format!("X{n}:2"), &format!("W/{n}#b")));
        lands.push(port("p/PT", &n.to_string(), &format!("W/{n}#a")));
    }
    let legs = fold(&lands, &[]);
    assert_eq!(places(&legs), ["p/JB", "p/PT"], "two legs: one line");
    assert_eq!(legs[0].ports.len(), 4);
    assert_eq!(legs[1].ends.len(), 4);
}

#[test]
fn a_harness_with_three_plugs_and_flying_leads_is_one_bundle_with_a_leg_per_place() {
    let lands = vec![
        connector("p/CAB", "X10", &["H/W1.1#a", "H/W1.2#a"]),
        connector("p/CAB", "X11", &["H/W2.1#a"]),
        connector("p/CAB", "X12", &["H/W3.1#a"]),
        // Two earth leads into the cabinet without a connector: one place.
        port("p/CAB", "PE1:PE", "H/W1.S#a"),
        port("p/CAB", "X1.S3:1", "H/W-D3#b"),
        // The leads at the junction box: one place.
        port("p/JB", "X2.1:1", "H/W1.1#b"),
        port("p/JB", "X2.2:1", "H/W1.2#b"),
        port("p/JB", "X2.5:1", "H/W2.1#b"),
    ];
    let open = [Open {
        io: "spare".into(),
        ends: vec!["H/W4.1#b".into(), "H/W4.2#b".into()],
        plug: None,
    }];
    let legs = fold(&lands, &open);
    assert_eq!(
        places(&legs),
        [
            "open spare",
            "p/CAB",
            "p/CAB p/CAB/X10",
            "p/CAB p/CAB/X11",
            "p/CAB p/CAB/X12",
            "p/JB"
        ]
    );
    assert_eq!(legs[1].ports, ["p/CAB/PE1:PE", "p/CAB/X1.S3:1"]);
    assert_eq!(legs[5].ports.len(), 3);
    assert_eq!(legs[2].ends, ["H/W1.1#a", "H/W1.2#a"]);
}

#[test]
fn a_single_conductor_is_its_own_line() {
    let legs = fold(
        &[port("p/A", "1", "c:W7#a"), port("p/B", "2", "c:W7#b")],
        &[],
    );
    assert_eq!(places(&legs), ["p/A", "p/B"]);
}

#[test]
fn a_pipe_is_its_own_line() {
    let legs = fold(
        &[
            port("p/HV", "b", "c:L-002#a"),
            port("p/PR", "inlet", "c:L-002#b"),
        ],
        &[],
    );
    assert_eq!(places(&legs), ["p/HV", "p/PR"]);
    assert_eq!(legs[0].ports, ["p/HV/b"]);
}
