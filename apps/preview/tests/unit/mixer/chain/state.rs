use super::{next, Chain, EffectSlot, Layout};

fn effects(count: usize) -> Vec<EffectSlot> {
    (0..count)
        .map(|i| EffectSlot {
            name: if i % 2 == 0 { "Multi Delay" } else { "EQ" }.into(),
            bypass: i % 3 == 0,
            instance: Some(i.to_string()),
            mix: 1.,
            visualizer: false,
            mix_lanes: Vec::new(),
            controls: Default::default(),
        })
        .collect()
}

#[test]
fn name_slot_and_bypass_share_the_original_chain_indices() {
    let mut chain = Chain::default();
    let fx = effects(9);
    chain.query = "delay".into();
    assert_eq!(chain.matches(&fx), [0, 2, 4, 6, 8]);
    chain.bypassed = true;
    assert_eq!(chain.matches(&fx), [0, 6]);
    chain.query = "#07".into();
    assert_eq!(chain.matches(&fx), [6]);
    chain.query = "8".into();
    assert!(chain.matches(&fx).is_empty());
    chain.query.clear();
    assert_eq!(chain.matches(&fx), [0, 3, 6]);
    chain.reset_owner();
    assert!(!chain.searching());
}

#[test]
fn a_result_follows_its_instance_across_equal_names_and_appends_reveal_the_tail() {
    let mut chain = Chain {
        open: true,
        query: "delay".into(),
        current: Some(2),
        ..Default::default()
    };
    let before = effects(6);
    let mut after = before.clone();
    after.swap(2, 4);
    chain.reconcile(&before, &after);
    assert_eq!(chain.current, Some(4));
    assert_eq!(chain.reveal.take(), Some(4));
    chain.reset_owner();
    chain.reconcile(&before, &effects(7));
    assert_eq!(chain.reveal.take(), Some(6));
}

#[test]
fn navigation_wraps_and_handles_deleted_hits() {
    assert_eq!(next(&[0, 6], Some(6), 1), Some(0));
    assert_eq!(next(&[0, 6], Some(0), -1), Some(6));
    assert_eq!(next(&[0, 6], Some(4), 1), Some(0));
    assert_eq!(next(&[], Some(1), -1), None);
}

#[test]
#[ignore = "release mixer UI search and device geometry microbenchmark"]
fn benchmark_chain_navigation() {
    use std::{hint::black_box, time::Instant};
    let layout = Layout::Devices;
    let chain = Chain {
        query: "delay".into(),
        ..Default::default()
    };
    for count in [32, 1024] {
        let fx = effects(count);
        let mut times = Vec::new();
        for i in 0..1100 {
            let start = Instant::now();
            let hits = chain.matches(black_box(&fx));
            let found = next(&hits, Some(i % count), 1).unwrap();
            black_box(layout.visible(count, layout.left(found), 1060.));
            if i >= 100 {
                times.push(start.elapsed().as_nanos());
            }
        }
        times.sort_unstable();
        eprintln!(
            "Chain {count}: p50={} ns p95={} ns p99={} ns",
            times[500], times[950], times[990]
        );
    }
}
