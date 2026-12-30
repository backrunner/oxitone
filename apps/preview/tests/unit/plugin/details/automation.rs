use super::{AutomationLaneSpec, DetailTarget, Links, ParameterScope::*};
use serde_json::{json, Value};

fn lane(id: &str, owner: &str, parameter: &str, scope: Value) -> AutomationLaneSpec {
    serde_json::from_value(json!({
        "id":id,
        "target":{"entityId":owner,"scope":scope,"parameterId":parameter},
        "source":{"kind":"constant","value":0.2}
    }))
    .unwrap()
}

#[test]
fn host_and_plugin_links_follow_the_slot_without_collisions_or_reordering() {
    let all = [
        lane("a", "bus", "insert.1.mix", Value::Null),
        lane("b", "bus", "insert.11.mix", Value::Null),
        lane("c", "fx", "mix", json!("plugin")),
        lane("d", "fx2", "mix", json!("effectHost")),
        lane("e", "fx", "mix", json!("effectHost")),
        lane("f", "bus", "insert.1.parameter.mix", Value::Null),
        lane("g", "bus", "insert.1.parameter.low.shelf.q", Value::Null),
        lane("h", "bus", "insert.1.parameter.mix", json!("plugin")),
        lane("i", "fx", "low.shelf.q", json!("plugin")),
        lane("j", "other", "insert.1.mix", Value::Null),
    ];
    let target = DetailTarget::BusInsert("bus".into(), 1);
    let mut links = Links::index(&all, &target, Some("fx"));
    assert_eq!(links.take(Plugin, "mix"), ["c", "f"]);
    assert_eq!(links.take(EffectHost, "mix"), ["a", "e"]);
    assert_eq!(links.take(Plugin, "low.shelf.q"), ["g", "i"]);
    let mut untyped = Links::index(&all, &target, None);
    assert_eq!(untyped.take(Plugin, "mix"), ["f"]);
    assert_eq!(untyped.take(EffectHost, "mix"), ["a"]);
}

#[test]
fn channel_names_shadow_only_unscoped_instrument_links() {
    let all = [
        lane("a", "keys", "level", Value::Null),
        lane("b", "synth", "level", json!("plugin")),
        lane("c", "keys", "oscA.position", Value::Null),
        lane("d", "synth", "oscA.position", json!("plugin")),
    ];
    let mut links = Links::index(
        &all,
        &DetailTarget::Instrument("keys".into()),
        Some("synth"),
    );
    assert_eq!(links.take(Plugin, "level"), ["b"]);
    assert_eq!(links.take(Plugin, "oscA.position"), ["c", "d"]);
}
