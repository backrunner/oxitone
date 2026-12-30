use super::Kind;
use crate::mixer::model::Strip;

fn strip(id: &str, instrument: bool) -> Strip {
    Strip {
        id: id.into(),
        name: id.into(),
        instrument,
        index: 0,
        color_index: 0,
        kind: String::new(),
        level: 1.,
        pan: 0.,
        mute: false,
        solo: false,
        source_controls: Default::default(),
        inputs: vec![],
        outputs: vec![],
        effects: vec![],
    }
}

#[test]
fn route_pickers_offer_every_bus_except_the_current_destination_and_existing_sends() {
    use crate::mixer::routing::routes::{Route, RouteKind};
    let mut strips = vec![strip("mix_master", false), strip("chn_a", true)];
    for i in 0..10 {
        strips.push(strip(&format!("mix_{i}"), false));
    }
    let output = Route {
        source: "chn_a".into(),
        destination: "mix_0".into(),
        kind: RouteKind::Output,
        source_name: "Keys".into(),
        destination_name: "Music".into(),
        ratio: 1.,
        pre_fader: false,
        automated: false,
    };
    strips[1].outputs.push(output.clone());
    strips[2].outputs.push(Route {
        source: "mix_0".into(),
        destination: "mix_1".into(),
        kind: RouteKind::Send,
        ..output
    });
    let candidates = |k: Kind, i: usize| {
        k.candidates(&strips[i], &strips)
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
    };
    let buses = candidates(Kind::Output, 1);
    assert_eq!(buses.len(), 10);
    assert!(buses.contains(&"mix_master") && !buses.contains(&"mix_0"));
    let sends = candidates(Kind::Send, 2);
    assert_eq!(sends.len(), 8);
    for id in ["mix_master", "mix_0", "mix_1", "chn_a"] {
        assert!(!sends.contains(&id));
    }
    assert_eq!(sends.last(), Some(&"mix_9"));
    assert!(!candidates(Kind::Send, 3).contains(&"mix_0"));
    assert!(candidates(Kind::Send, 0).is_empty());
    assert!(candidates(Kind::Send, 1).is_empty());
    let mut second = strips[2].outputs[0].clone();
    second.source = "mix_1".into();
    second.destination = "mix_2".into();
    second.kind = RouteKind::Sidechain;
    strips[3].outputs.push(second);
    assert!(!Kind::Send
        .candidates(&strips[4], &strips)
        .iter()
        .any(|s| s.id == "mix_0" || s.id == "mix_1"));
}
