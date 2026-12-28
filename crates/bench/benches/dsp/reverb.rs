//! Compare sustained input, silent decay and explicit subnormal buffers.
use super::{denormal_tail, noise_buffer, SEED, SR};
use criterion::Criterion;
use std::hint::black_box;

pub(super) fn bench_reverb_denormal(c: &mut Criterion) {
    use oxitone_graph::{HostContext, ProcessContext};

    let _guard = oxitone_dsp::ftz::FtzGuard::new();
    let plugins = oxitone_mixer::builtin_effect_plugins();
    let reverb = plugins
        .iter()
        .find(|p| p.descriptor().plugin_id == "oxitone.reverb")
        .expect("oxitone.reverb built-in");

    let host = HostContext {
        sample_rate: SR,
        max_block_size: 128,
    };
    let silence_l = vec![0.0f32; 128];
    let silence_r = vec![0.0f32; 128];
    let noise_l = noise_buffer(SEED, 128);
    let noise_r = noise_buffer(SEED ^ 1, 128);

    let make_instance = || {
        let mut inst = reverb.create(&host);
        inst.prepare(SR, 128);
        inst
    };

    let run_block = |inst: &mut dyn oxitone_graph::PluginInstance,
                     in_l: &[f32],
                     in_r: &[f32],
                     out_l: &mut [f32],
                     out_r: &mut [f32]| {
        let inputs: [&[f32]; 2] = [in_l, in_r];
        let mut outputs: [&mut [f32]; 2] = [out_l, out_r];
        let mut ctx = ProcessContext {
            frames: 128,
            sample_rate: SR,
            inputs: &inputs,
            outputs: &mut outputs,
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        };
        inst.process(&mut ctx);
    };

    let mut group = c.benchmark_group("dsp/denormal");
    let tail = denormal_tail(256);
    for (label, left, right) in [
        ("reverb_active_input_block", &noise_l[..], &noise_r[..]),
        ("reverb_subnormal_input_block", &tail[128..], &tail[128..]),
    ] {
        group.bench_function(label, |b| {
            let mut inst = make_instance();
            let mut out_l = vec![0.0f32; 128];
            let mut out_r = vec![0.0f32; 128];
            b.iter(|| {
                run_block(
                    inst.as_mut(),
                    black_box(left),
                    black_box(right),
                    &mut out_l,
                    &mut out_r,
                );
                black_box((&out_l, &out_r));
            });
        });
    }
    group.bench_function("reverb_silent_after_impulse_block", |b| {
        let mut inst = make_instance();
        let mut out_l = vec![0.0f32; 128];
        let mut out_r = vec![0.0f32; 128];
        // Warm the reverb for two seconds after an impulse. Guarded
        // feedback stages may already have flushed their state to zero.
        let mut impulse_l = vec![0.0f32; 128];
        impulse_l[0] = 1.0;
        run_block(
            inst.as_mut(),
            &impulse_l,
            &silence_r,
            &mut out_l,
            &mut out_r,
        );
        for _ in 0..750 {
            run_block(
                inst.as_mut(),
                &silence_l,
                &silence_r,
                &mut out_l,
                &mut out_r,
            );
        }
        b.iter(|| {
            run_block(
                inst.as_mut(),
                black_box(&silence_l),
                black_box(&silence_r),
                &mut out_l,
                &mut out_r,
            );
            black_box((&out_l, &out_r));
        });
    });
    group.finish();
}
