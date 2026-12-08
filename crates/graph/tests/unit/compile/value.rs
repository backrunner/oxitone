use super::*;
use oxitone_core::wire::{ParameterMapping, ParameterRate, ParameterSmoothing, ParameterUnit};
use oxitone_transport::automation::CompiledAutomation;

fn spec(min: f64, max: f64, mapping: ParameterMapping) -> ParameterSpec {
    ParameterSpec {
        id: "p".into(),
        label: "p".into(),
        unit: ParameterUnit::Normalized,
        min,
        max,
        default: min,
        smoothing: ParameterSmoothing::Linear,
        rate: ParameterRate::Control,
        automation: Some(true),
        mapping: Some(mapping),
    }
}

#[test]
fn normalized_mapping_linear_log_bipolar() {
    let linear = spec(0.0, 2.0, ParameterMapping::Linear);
    assert_eq!(map_normalized(&linear, 0.5), 1.0);
    let log = spec(20.0, 999.0, ParameterMapping::Log);
    let mid = map_normalized(&log, 0.5);
    assert!((mid - (20.0f64 * 999.0).sqrt()).abs() < 1e-9);
    let bipolar = spec(-1.0, 1.0, ParameterMapping::Bipolar);
    assert_eq!(map_normalized(&bipolar, 0.75), 0.5);
    // Out-of-range lane outputs clamp first.
    assert_eq!(map_normalized(&linear, 1.5), 2.0);
}

#[test]
fn combine_rules_apply_in_order() {
    assert_eq!(combine_value(None, AutomationCombine::Add, 0.5), 0.5);
    assert_eq!(
        combine_value(Some(0.4), AutomationCombine::Replace, 0.7),
        0.7
    );
    assert_eq!(combine_value(Some(0.4), AutomationCombine::Add, 0.7), 1.1);
    assert_eq!(
        combine_value(Some(0.4), AutomationCombine::Multiply, 0.5),
        0.2
    );
    assert_eq!(combine_value(Some(0.4), AutomationCombine::Max, 0.7), 0.7);
}

#[test]
fn lane_beat_loop_wraps_and_holds() {
    let lane = |loop_start, loop_length, loop_end, last_beat| CompiledLane {
        placements: None,
        automation: CompiledAutomation::compile(
            &oxitone_core::wire::AutomationSourceSpec::Constant { value: 1.0 },
            1,
        )
        .unwrap(),
        combine: AutomationCombine::Replace,
        loop_start,
        loop_length,
        loop_end,
        last_beat,
    };
    let looping = lane(2.0, Some(4.0), Some(10.0), None);
    assert_eq!(lane_beat(&looping, 0.5), 0.5); // before the loop
    assert_eq!(lane_beat(&looping, 3.0), 3.0);
    assert_eq!(lane_beat(&looping, 6.5), 2.5); // wraps into the region
    assert_eq!(lane_beat(&looping, 9.75), 5.75);
    assert_eq!(lane_beat(&looping, 12.0), 6.0); // past the end: holds
    let bounded = lane(0.0, None, None, Some(3.0));
    assert_eq!(lane_beat(&bounded, 5.0), 3.0);
    let free = lane(0.0, None, None, None);
    assert_eq!(lane_beat(&free, 42.0), 42.0);
}
