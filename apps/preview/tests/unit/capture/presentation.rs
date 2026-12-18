use super::{device_on, DetailTarget};
use serde_json::json;

#[test]
fn performance_images_use_the_requested_instrument_channel_or_bus_slot() {
    let mut song = crate::engine::tests::engine()
        .current
        .unwrap()
        .snapshot
        .clone();
    let insert = |id: &str| json!({"pluginId":id,"pluginVersion":"1.0.0","parameters":{}});
    song.channels[0]
        .effect_chain
        .push(serde_json::from_value(insert("oxitone.eq")).unwrap());
    song.mixer_channels.push(
        serde_json::from_value(json!({
            "id":"mix_master", "name":"Master", "level":1, "balance":0,
            "inserts":[insert("oxitone.spectrum"), insert("oxitone.loudness")], "sends":[]
        }))
        .unwrap(),
    );
    assert_eq!(
        device_on(&song, "chn_keys", "oxitone.wavetable"),
        Some(DetailTarget::Instrument("chn_keys".into()))
    );
    assert_eq!(
        device_on(&song, "chn_keys", "oxitone.eq"),
        Some(DetailTarget::ChannelInsert("chn_keys".into(), 0))
    );
    assert_eq!(
        device_on(&song, "mix_master", "oxitone.loudness"),
        Some(DetailTarget::BusInsert("mix_master".into(), 1))
    );
    assert_eq!(device_on(&song, "mix_master", "oxitone.eq"), None);
    assert_eq!(device_on(&song, "chn_keys", "oxitone.spectrum"), None);
}
