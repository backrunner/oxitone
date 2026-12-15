use oxitone_core::wire::ResampleQuality;
use oxitone_graph::{
    CreateContext, HostContext, ParameterEvent, Plugin, PluginInstance, PluginResources,
    ProcessContext,
};

fn configured(plugin: &dyn Plugin, output: f64) -> Box<dyn PluginInstance> {
    let host = HostContext {
        sample_rate: 48000.,
        max_block_size: 128,
    };
    let parameters = [("driveDb".to_owned(), 20.), ("outputDb".to_owned(), output)].into();
    let mut processor = plugin
        .try_create_v3(&CreateContext {
            host: &host,
            resample_quality: ResampleQuality::Sinc256,
            parameters: &parameters,
            state: None,
            resources: &PluginResources::new(),
            callbacks: None,
        })
        .unwrap();
    processor.prepare(host.sample_rate, host.max_block_size);
    assert!(processor.initial_parameters_applied());
    processor
}

fn block(instance: &mut dyn PluginInstance, events: &[ParameterEvent<'_>]) -> [f32; 128] {
    let mut left = [0.; 128];
    let mut right = [0.; 128];
    let input = [0.16; 128];
    instance.process(&mut ProcessContext {
        frames: 128,
        sample_rate: 48000.,
        inputs: &[&input, &input],
        outputs: &mut [&mut left, &mut right],
        note_events: &[],
        parameter_events: events,
        sidechain: None,
        transport: None,
    });
    left
}

fn check_gains(plugin: &dyn Plugin) {
    let mut unity = configured(plugin, 0.);
    let mut quiet = configured(plugin, -20.);
    let reference = block(unity.as_mut(), &[]);
    let first = block(quiet.as_mut(), &[]);
    assert!(reference[90].abs() > 0.2);
    for (a, b) in first.iter().zip(reference) {
        assert!((a - b * 0.1).abs() < 1e-6);
    }
    quiet.reset();
    assert_eq!(first, block(quiet.as_mut(), &[]));

    // A live gain change still takes several blocks to reach its new value.
    let change = ParameterEvent {
        frame_offset: 0,
        parameter_id: "outputDb",
        value: 0.,
    };
    let raised = block(quiet.as_mut(), &[change]);
    let full = block(unity.as_mut(), &[]);
    let ratio = raised[100] / full[100];
    assert!(
        ratio > 0.1 && ratio < 0.6,
        "unexpected live gain ratio {ratio}"
    );
}

#[test]
fn saturator_starts_at_preset_gain_and_smooths_live_changes() {
    check_gains(&super::saturator::SaturatorPlugin);
}

#[cfg(feature = "effects-full")]
#[test]
fn distortion_starts_at_preset_gain_and_smooths_live_changes() {
    check_gains(&super::distortion::DistortionPlugin);
}
