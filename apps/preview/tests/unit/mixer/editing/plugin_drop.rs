use super::resolve;
use crate::{
    mixer::inserts::insert::Zone,
    mixer::model::{EffectSlot, Strip},
};

fn strip(instrument: bool) -> Strip {
    let effect = |instance: Option<&str>| EffectSlot {
        controls: Default::default(),
        instance: instance.map(str::to_owned),
        name: "Delay".into(),
        visualizer: false,
        bypass: false,
        mix: 1.,
        mix_lanes: Vec::new(),
    };
    Strip {
        id: "c".into(),
        name: "Keys".into(),
        kind: "Wavetable".into(),
        instrument,
        source_controls: Default::default(),
        index: 1,
        color_index: 0,
        level: 1.,
        pan: 0.,
        mute: false,
        solo: false,
        effects: vec![effect(Some("fx")), effect(None)],
        outputs: vec![],
        inputs: vec![],
    }
}

#[test]
fn effects_replace_addressed_inserts_and_otherwise_append() {
    assert_eq!(resolve(&strip(true), Zone::Insert(0), false), Some(Some(0)));
    assert_eq!(resolve(&strip(true), Zone::Strip, false), Some(None));
    // Legacy inserts without an instance cannot be replaced by identity.
    assert_eq!(resolve(&strip(false), Zone::Insert(1), false), Some(None));
}

#[test]
fn instruments_only_land_on_channels() {
    assert_eq!(resolve(&strip(true), Zone::Insert(0), true), Some(None));
    assert_eq!(resolve(&strip(false), Zone::Strip, true), None);
}
