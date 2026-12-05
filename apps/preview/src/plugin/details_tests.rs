use crate::{
    engine::runtime::Engine,
    engine::wire,
    plugin::details::{resolve, DetailTarget},
};
use oxitone_core::wire::{EffectRef, ProjectSnapshot};
use serde_json::json;

fn accept(engine: &mut Engine, mut snapshot: ProjectSnapshot) {
    snapshot.revision = engine.current.as_ref().unwrap().snapshot.revision + 1;
    let revision = snapshot.revision;
    let frame = wire::decode(
        json!({"protocolVersion":"1.0", "type":"snapshot", "snapshot":snapshot,
        "assetBaseDir":"/tmp", "hash":"ab".repeat(32)}),
    )
    .unwrap();
    let result = engine.handle(frame);
    assert_eq!(result["revision"], revision.to_string(), "{result}");
}
fn delay(mix: f64) -> EffectRef {
    serde_json::from_value(
        json!({"pluginId":"oxitone.delay", "pluginVersion":"1.0.0", "parameters":{}, "mix":mix}),
    )
    .unwrap()
}

#[test]
fn panel_identity_follows_reordering_and_detaches_on_replacement() {
    let mut engine = crate::engine::tests::engine();
    let mut snapshot = engine.current.as_ref().unwrap().snapshot.clone();
    snapshot.protocol_version = "1.2".into();
    let mut first = delay(0.4);
    first.instance_id = Some("ins_first".into());
    let mut second = delay(0.8);
    second.instance_id = Some("ins_second".into());
    snapshot.channels[0].effect_chain = vec![first, second];
    accept(&mut engine, snapshot);
    let p = engine.current.as_ref().unwrap();
    let target = DetailTarget::ChannelInsert(p.snapshot.channels[0].id.clone(), 0);
    let identity = crate::plugin::identity::key(p, &target);
    let mut snapshot = p.snapshot.clone();
    snapshot.channels[0].effect_chain.swap(0, 1);
    accept(&mut engine, snapshot);
    let p = engine.current.as_ref().unwrap();
    let current = crate::plugin::identity::follow(p, &target, &identity).unwrap();
    assert_eq!(current.slot(), Some(1));
    assert_eq!(resolve(p, &current).unwrap().source["mix"], 0.4);
    let mut snapshot = p.snapshot.clone();
    snapshot.channels[0].effect_chain[1].instance_id = Some("ins_replacement".into());
    accept(&mut engine, snapshot);
    assert!(
        crate::plugin::identity::follow(engine.current.as_ref().unwrap(), &target, &identity)
            .is_none()
    );
}

#[test]
fn instrument_details_merge_source_defaults_and_scoped_automation() {
    let mut engine = crate::engine::tests::engine();
    let target = DetailTarget::Instrument("chn_keys".into());
    let initial = resolve(engine.current.as_ref().unwrap(), &target).unwrap();
    assert!(!initial.parameters.is_empty());
    assert!(initial
        .parameters
        .iter()
        .all(|p| !p.explicit && p.value == p.spec.default));
    let spec = initial
        .parameters
        .iter()
        .find(|p| p.spec.automation == Some(true))
        .unwrap()
        .spec
        .clone();
    let mut snapshot = engine.current.as_ref().unwrap().snapshot.clone();
    snapshot.channels[0]
        .instrument
        .parameters
        .insert(spec.id.clone(), spec.max);
    snapshot.automation.push(
        serde_json::from_value(
            json!({"id":"auto_details", "target":{"entityId":"chn_keys", "parameterId":spec.id},
        "source":{"kind":"constant", "value":0.3}}),
        )
        .unwrap(),
    );
    accept(&mut engine, snapshot);
    let detail = resolve(engine.current.as_ref().unwrap(), &target).unwrap();
    let parameter = detail
        .parameters
        .iter()
        .find(|p| p.spec.id == spec.id)
        .unwrap();
    assert!(parameter.explicit);
    assert_eq!(
        parameter.value, spec.max,
        "show source, not the evaluated automation value"
    );
    assert_eq!(parameter.automation, ["auto_details"]);
    assert_eq!(parameter.fraction(), 1.);
    assert!(detail.info.library.is_none());
}

#[test]
fn typed_instance_automation_and_discrete_scales_resolve_for_binary_and_enum_params() {
    let mut engine = crate::engine::tests::engine();
    let mut snapshot = engine.current.as_ref().unwrap().snapshot.clone();
    snapshot.protocol_version = "1.2".into();
    let mut ps: EffectRef = serde_json::from_value(
        json!({"pluginId":"oxitone.pitch-shifter", "pluginVersion":"1.0.0", "parameters":{}}),
    )
    .unwrap();
    ps.instance_id = Some("ins_ps".into());
    let mut iso: EffectRef = serde_json::from_value(
        json!({"pluginId":"oxitone.isolator", "pluginVersion":"1.0.0", "parameters":{}}),
    )
    .unwrap();
    iso.instance_id = Some("ins_iso".into());
    snapshot.channels[0].effect_chain = vec![ps, iso];
    snapshot.automation.push(
        serde_json::from_value(json!({
            "id": "auto_ps_mode",
            "target": {"entityId": "ins_ps", "parameterId": "mode", "scope": "plugin"},
            "source": {"kind": "constant", "value": 0.5}
        }))
        .unwrap(),
    );
    snapshot.automation.push(
        serde_json::from_value(json!({
            "id": "auto_iso_kill",
            "target": {"entityId": "ins_iso", "parameterId": "lowKill", "scope": "plugin"},
            "source": {"kind": "constant", "value": 1.0}
        }))
        .unwrap(),
    );
    snapshot.automation.push(
        serde_json::from_value(json!({
            "id": "auto_iso_bypass",
            "target": {"entityId": "ins_iso", "parameterId": "bypass", "scope": "effectHost"},
            "source": {"kind": "constant", "value": 1.0}
        }))
        .unwrap(),
    );
    accept(&mut engine, snapshot);
    let project = engine.current.as_ref().unwrap();
    let ps_detail = resolve(
        project,
        &DetailTarget::ChannelInsert(project.snapshot.channels[0].id.clone(), 0),
    )
    .unwrap();
    let mode_p = ps_detail
        .parameters
        .iter()
        .find(|p| !p.host && p.spec.id == "mode")
        .unwrap();
    assert_eq!(mode_p.automation, ["auto_ps_mode"]);

    let iso_detail = resolve(
        project,
        &DetailTarget::ChannelInsert(project.snapshot.channels[0].id.clone(), 1),
    )
    .unwrap();
    assert_eq!(
        iso_detail
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == "lowKill")
            .unwrap()
            .automation,
        ["auto_iso_kill"]
    );
    assert_eq!(
        iso_detail
            .parameters
            .iter()
            .find(|p| p.host && p.spec.id == "bypass")
            .unwrap()
            .automation,
        ["auto_iso_bypass"]
    );

    let mode_lane = project
        .snapshot
        .automation
        .iter()
        .find(|l| l.id == "auto_ps_mode")
        .unwrap();
    let mode_scale = crate::automation::discrete::resolve(project, mode_lane).unwrap();
    assert_eq!(mode_scale.labels, ["Pitch", "Tune Hz", "Shift Hz"]);
    assert_eq!(mode_scale.snap(0.4), 0.5);
    assert_eq!(mode_scale.snap(0.9), 1.0);

    let kill_lane = project
        .snapshot
        .automation
        .iter()
        .find(|l| l.id == "auto_iso_kill")
        .unwrap();
    let kill_scale = crate::automation::discrete::resolve(project, kill_lane).unwrap();
    assert_eq!(kill_scale.labels, ["Off", "On"]);
    assert_eq!(kill_scale.snap(0.2), 0.0);
    assert_eq!(kill_scale.snap(0.6), 1.0);

    let bypass_lane = project
        .snapshot
        .automation
        .iter()
        .find(|l| l.id == "auto_iso_bypass")
        .unwrap();
    let bypass_scale = crate::automation::discrete::resolve(project, bypass_lane).unwrap();
    assert_eq!(bypass_scale.labels, ["Enabled", "Bypassed"]);
}

#[test]
fn repeated_effects_and_master_inserts_have_distinct_addresses_and_host_values() {
    let mut engine = crate::engine::tests::engine();
    let mut snapshot = engine.current.as_ref().unwrap().snapshot.clone();
    snapshot.channels[0].effect_chain = vec![delay(0.25), delay(0.75)];
    snapshot.channels[0].effect_chain[0].bypass = Some(true);
    snapshot.mixer_channels.push(
        serde_json::from_value(
            json!({"id":"mix_master", "name":"Main output", "level":1, "balance":0,
        "inserts":[delay(0.5)], "sends":[]}),
        )
        .unwrap(),
    );
    snapshot.automation.push(
        serde_json::from_value(
            json!({"id":"auto_wet", "target":{"entityId":"chn_keys", "parameterId":"insert.0.mix"},
        "source":{"kind":"constant", "value":0.1}}),
        )
        .unwrap(),
    );
    accept(&mut engine, snapshot);
    let project = engine.current.as_ref().unwrap();
    for (target, mix) in [
        (DetailTarget::ChannelInsert("chn_keys".into(), 0), 0.25),
        (DetailTarget::ChannelInsert("chn_keys".into(), 1), 0.75),
        (DetailTarget::BusInsert("mix_master".into(), 0), 0.5),
    ] {
        let detail = resolve(project, &target).unwrap();
        let wet = detail
            .parameters
            .iter()
            .find(|p| p.host && p.spec.id == "mix")
            .unwrap();
        assert_eq!(wet.value, mix);
        assert_eq!(wet.automation.len(), usize::from(mix == 0.25));
        assert!(detail.parameters.iter().any(|p| !p.host && !p.explicit));
        if mix == 0.25 {
            assert_eq!(
                detail
                    .parameters
                    .iter()
                    .find(|p| p.host && p.spec.id == "bypass")
                    .unwrap()
                    .value,
                1.
            );
        }
    }
    assert!(resolve(project, &DetailTarget::Instrument("mix_master".into())).is_none());
}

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

#[test]
fn vst3_details_use_persisted_values_and_the_plugin_name() {
    let engine = crate::engine::tests::engine();
    let old = engine.current.as_ref().unwrap();
    let mut project = crate::engine::model::ViewProject {
        snapshot: old.snapshot.clone(),
        plan: old.plan.clone(),
        telemetry: old.telemetry.clone(),
        graph_latency: old.graph_latency,
        pattern_labels: Default::default(),
        automation_previews: Default::default(),
        plugins: old.plugins.clone(),
        panels: old.panels.clone(),
        mixer_strips: Default::default(),
        playlist: Default::default(),
        export_source: Default::default(),
        sample_waveforms: Default::default(),
    };
    let channel = &mut project.snapshot.channels[0];
    let mut info = project.plugins[&(
        channel.instrument.plugin_id.clone(),
        channel.instrument.plugin_version.clone(),
    )]
        .clone();
    let id = "vst3.11111111111111111111111111111111";
    info.descriptor.plugin_id = id.into();
    info.library = Some(crate::plugin::catalog::LibraryInfo {
        path: "/Fixture.vst3".into(),
        sha256: "a".repeat(64),
        display_name: Some("VST3 fixture synth".into()),
    });
    let parameter = info.descriptor.parameters[0].id.clone();
    channel.instrument.plugin_id = id.into();
    channel.instrument.parameters.clear();
    channel.instrument.state = Some(json!({"parameters": {parameter.clone(): 0.2}}));
    project
        .plugins
        .insert((id.into(), channel.instrument.plugin_version.clone()), info);
    let target = DetailTarget::Instrument(channel.id.clone());
    let detail = resolve(&project, &target).unwrap();
    assert_eq!(detail.name, "VST3 fixture synth");
    assert_eq!(detail.parameters[0].value, 0.2);
    project.snapshot.channels[0]
        .instrument
        .parameters
        .insert(parameter, 0.7);
    assert_eq!(resolve(&project, &target).unwrap().parameters[0].value, 0.7);
    project.snapshot.channels[0].instrument.instance_id = Some("ins_configured".into());
    let info = project
        .plugins
        .get_mut(&(id.into(), "1.0.0".into()))
        .unwrap();
    let mut configured = info.descriptor.clone();
    configured.parameters.truncate(1);
    configured.parameters[0].id = "7".into();
    configured.parameters[0].label = "Expanded gain".into();
    configured.parameters[0].automation = Some(true);
    info.instances
        .insert("ins_configured".into(), std::sync::Arc::new(configured));
    let detail = resolve(&project, &target).unwrap();
    assert_eq!(detail.parameters.len(), 1);
    assert_eq!(detail.parameters[0].spec.id, "7");
    assert_eq!(detail.parameters[0].spec.automation, Some(true));
    let lane = serde_json::from_value(json!({"id":"auto_changed", "target":{
        "entityId":"ins_configured", "parameterId":"7", "scope":"plugin"},
        "source":{"kind":"constant","value":0.25}}))
    .unwrap();
    assert_eq!(project.automation_target(&lane).parameter, "Expanded gain");
    project.snapshot.channels[0].instrument.instance_id = Some("ins_unchanged".into());
    assert_ne!(
        resolve(&project, &target).unwrap().parameters[0].spec.id,
        "7"
    );
    let wide = crate::automation::discrete::DiscreteScale {
        labels: (1..=64).map(|n| n.to_string()).collect(),
    };
    let thinned = wide.axis_labels(7);
    assert_eq!(thinned.len(), 7);
    assert_eq!(thinned.first().map(String::as_str), Some("64"));
    assert_eq!(thinned.last().map(String::as_str), Some("1"));
}
