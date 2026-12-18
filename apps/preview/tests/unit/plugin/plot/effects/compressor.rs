use super::{response, Input};
use crate::plugin::plot::tests::details;

#[test]
fn time_handles_are_on_the_step_at_one_time_constant_and_invert_on_their_own_half() {
    let d = details(
        oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == "oxitone.compressor")
            .unwrap()
            .descriptor()
            .clone(),
    );
    let p = Input {
        details: &d,
        sample_rate: 48_000.,
    };
    let step = response(&p);
    let target = step.traces[0].points[128].1;
    assert!((target - 13.5 / 18.).abs() < 1e-5);
    let attack = &step.handles[0];
    let release = &step.handles[1];
    assert!((attack.position.1 / target - (1. - (-1f32).exp())).abs() < 1e-5);
    assert!((release.position.1 / target - (-1f32).exp()).abs() < 1e-5);
    for (index, h) in step.handles.iter().enumerate() {
        let axis = h.x.as_ref().unwrap();
        let start = 0.5 * index as f64;
        let range = axis.range;
        assert!(range.value(start).abs() < 1e-8);
        let spec = &d
            .parameters
            .iter()
            .find(|d| d.spec.id == axis.parameter)
            .unwrap()
            .spec;
        for ms in [spec.min, spec.default, spec.max] {
            let x = range.fraction(ms);
            assert!(x > start && x < start + 0.5);
            assert!((range.value(x) - ms).abs() < 1e-6);
        }
        assert!((range.value(h.position.0 as f64) - spec.default).abs() < 0.001);
    }
}
