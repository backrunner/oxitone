//! Resolve one local VST3-style instance without loading a library or creating an audio device.
use crate::{
    engine::model::ViewProject,
    plugin::details::{resolve, DetailTarget},
};
use serde_json::json;
use std::{sync::Arc, time::Instant};

fn project(parameters: usize, lanes: usize) -> (ViewProject, DetailTarget) {
    let mut project = Arc::into_inner(crate::engine::tests::engine().current.unwrap()).unwrap();
    let channel = &mut project.snapshot.channels[0];
    let instrument = &mut channel.instrument;
    let mut info = project
        .plugins
        .remove(&(
            instrument.plugin_id.clone(),
            instrument.plugin_version.clone(),
        ))
        .unwrap();
    let mut configured = info.descriptor_for(None).as_ref().clone();
    let template = configured.parameters[0].clone();
    instrument.plugin_id = "vst3.12345678901234567890123456789012".into();
    instrument.instance_id = Some("ins_dense".into());
    configured.plugin_id = instrument.plugin_id.clone();
    configured.parameters = (0..parameters)
        .map(|number| {
            let mut p = template.clone();
            p.id = number.to_string();
            p.label = "Dense parameter".into();
            p
        })
        .collect();
    info.instances
        .insert("ins_dense".into(), Arc::new(configured));
    project.plugins.insert(
        (
            instrument.plugin_id.clone(),
            instrument.plugin_version.clone(),
        ),
        info,
    );
    project.snapshot.automation = (0..lanes)
        .map(|n| {
            serde_json::from_value(json!({
                "id":format!("autom_{n}"),
                "target":{"entityId":"ins_dense","scope":"plugin","parameterId":(n*2).to_string()},
                "source":{"kind":"constant","value":0.25}
            }))
            .unwrap()
        })
        .collect();
    let target = DetailTarget::Instrument(channel.id.clone());
    (project, target)
}

#[test]
fn duplicate_labels_do_not_join_distinct_automation_targets() {
    let (project, target) = project(4096, 2048);
    let details = resolve(&project, &target).unwrap();
    for (i, p) in details.parameters.iter().enumerate() {
        if i % 2 == 0 {
            assert_eq!(p.automation, [format!("autom_{}", i / 2)]);
        } else {
            assert!(p.automation.is_empty());
        }
    }
}

#[test]
#[ignore = "parameter inspector resolution benchmark"]
fn benchmark_dense_resolution() {
    for lanes in [0, 2048] {
        let (project, target) = project(4096, lanes);
        let mut times = Vec::new();
        for index in 0..43 {
            let started = Instant::now();
            let details = std::hint::black_box(resolve(&project, &target).unwrap());
            let us = started.elapsed().as_secs_f64() * 1e6;
            assert_eq!(details.parameters.len(), 4096);
            assert_eq!(
                details
                    .parameters
                    .iter()
                    .filter(|p| !p.automation.is_empty())
                    .count(),
                lanes
            );
            if index >= 3 {
                times.push(us);
            }
        }
        times.sort_by(f64::total_cmp);
        eprintln!(
            "Dense inspector resolution {}",
            json!({
                "parameters":4096,"lanes":lanes,"warmups":3,"samples":times.len(),
                "p50Us":times[19],"p95Us":times[37],"p99Us":times[39],
            })
        );
    }
}
