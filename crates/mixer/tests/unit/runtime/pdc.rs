use super::*;
use oxitone_core::wire::{MixerChannelSpec, SendSpec};
use oxitone_graph::topology::build_mixer_routing;

fn channel(id: &str, destinations: &[&str]) -> MixerChannelSpec {
    MixerChannelSpec {
        insert_routes: None,
        id: id.to_string(),
        name: None,
        level: 1.0,
        balance: 0.0,
        master_send_ratio: Some(1.0),
        inserts: vec![],
        sends: destinations
            .iter()
            .map(|destination| SendSpec {
                destination_id: destination.to_string(),
                ratio: 1.0,
                pre_fader: None,
                sidechain: None,
            })
            .collect(),
        mute: None,
        solo: None,
    }
}

#[test]
fn parallel_paths_align_to_the_longest() {
    // a -> c with 10 frames of insert latency, b -> c with none.
    let routing = build_mixer_routing(&[
        channel("a", &["c"]),
        channel("b", &["c"]),
        channel("c", &[]),
    ])
    .unwrap();
    let mut latencies = BTreeMap::new();
    latencies.insert("a".to_string(), 10u64);
    let plan = plan_pdc(&routing, &latencies);
    // Edge b->c is delayed by 10 so both paths land together.
    assert_eq!(
        plan.edge_delays[&("b".to_string(), "c".to_string(), false)],
        10
    );
    assert_eq!(
        plan.edge_delays[&("a".to_string(), "c".to_string(), false)],
        0
    );
    assert_eq!(plan.bus_output_latency["c"], 10);
    assert_eq!(plan.graph_latency_frames, 10);
}

#[test]
fn delay_line_shifts_by_exact_frames() {
    let mut line = DelayLine::new(8, 4);
    line.set_delay(3);
    let input_l = [1.0f32, 0.0, 0.0, 0.0];
    let input_r = [0.5f32, 0.0, 0.0, 0.0];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    line.process_add(&input_l, &input_r, 1.0, &mut out_l, &mut out_r);
    assert_eq!(out_l, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(out_r[3], 0.5);
}
