use super::{accept, delay, json, resolve, wire, DetailTarget};

#[test]
fn watch_reordering_removal_and_return_follow_the_addressed_slot() {
    let mut engine = crate::engine::tests::engine();
    let mut snapshot = engine.current.as_ref().unwrap().snapshot.clone();
    snapshot.channels[0].effect_chain = vec![delay(0.2), delay(0.9)];
    accept(&mut engine, snapshot.clone());
    let first = DetailTarget::ChannelInsert("chn_keys".into(), 0);
    let second = DetailTarget::ChannelInsert("chn_keys".into(), 1);
    snapshot.channels[0].effect_chain.remove(0);
    accept(&mut engine, snapshot.clone());
    assert_eq!(
        resolve(engine.current.as_ref().unwrap(), &first)
            .unwrap()
            .source["mix"],
        0.9
    );
    assert!(resolve(engine.current.as_ref().unwrap(), &second).is_none());
    snapshot.channels[0].effect_chain.clear();
    accept(&mut engine, snapshot.clone());
    assert!(resolve(engine.current.as_ref().unwrap(), &first).is_none());
    snapshot.channels[0].effect_chain.push(delay(0.6));
    accept(&mut engine, snapshot);
    assert_eq!(
        resolve(engine.current.as_ref().unwrap(), &first)
            .unwrap()
            .source["mix"],
        0.6
    );
}

#[test]
fn rejected_watch_keeps_the_last_accepted_detail_and_descriptor() {
    let mut engine = crate::engine::tests::engine();
    let old = engine.current.as_ref().unwrap().clone();
    let mut snapshot = old.snapshot.clone();
    snapshot.revision += 1;
    snapshot.channels[0].instrument.plugin_id = "missing.plugin".into();
    let frame = wire::decode(
        json!({"protocolVersion":"1.0", "type":"snapshot", "snapshot":snapshot,
        "assetBaseDir":"/tmp", "hash":"ab".repeat(32)}),
    )
    .unwrap();
    assert_eq!(engine.handle(frame)["type"], "rejected");
    assert!(std::sync::Arc::ptr_eq(
        &old,
        engine.current.as_ref().unwrap()
    ));
    assert_eq!(
        resolve(&old, &DetailTarget::Instrument("chn_keys".into()))
            .unwrap()
            .info
            .descriptor
            .plugin_id,
        "oxitone.wavetable"
    );
}
