use super::*;

#[test]
fn changing_stems_preserves_dots_unicode_and_the_selected_codec() {
    let mut ui = ExportUi::default();
    ui.output_path = "/Music/夜航.02.wav".into();
    assert_eq!(ui.to_render_options().if_exists, OutputPolicy::Number);
    ui.set_stems(StemMode::Tracks);
    assert_eq!(ui.output_path, "/Music/夜航.02-stems");
    ui.set_stems(StemMode::MixerChannels);
    ui.set_format(AudioExportFormat::Flac);
    assert_eq!(ui.output_path, "/Music/夜航.02-stems");
    ui.set_stems(StemMode::None);
    assert_eq!(ui.output_path, "/Music/夜航.02.flac");
    ui.replace_target = Some(ui.output_path.clone().into());
    assert_eq!(ui.to_render_options().if_exists, OutputPolicy::Replace);
    ui.set_format(AudioExportFormat::Wav);
    assert_eq!(ui.to_render_options().if_exists, OutputPolicy::Number);
    assert_eq!(ui.output_path, "/Music/夜航.02.wav");
}

#[test]
fn export_resampling_is_independent_of_format_depth_and_codec_quality() {
    let mut ui = ExportUi::default();
    assert_eq!(ui.resample_quality, ResampleQuality::Sinc256);
    assert_eq!(ui.to_render_options().resample_quality, None);
    ui.set_bit_depth(BitDepth::Pcm24);
    for tier in [ResampleQuality::Sinc64, ResampleQuality::Sinc512] {
        ui.resample_quality = tier;
        ui.set_format(AudioExportFormat::Ogg);
        let ogg = ui.to_render_options();
        assert_eq!(ogg.quality, Some(ui.ogg_quality));
        assert_eq!(ogg.resample_quality, Some(tier));
        ui.set_format(AudioExportFormat::Wav);
        let wav = ui.to_render_options();
        assert_eq!(wav.bit_depth, BitDepth::Pcm24);
        assert_eq!(wav.resample_quality, Some(tier));
        ui.resample_quality = ResampleQuality::Sinc256;
        assert_eq!(ui.to_render_options().resample_quality, None);
    }
}

#[test]
fn format_switch_updates_extension_and_remembers_per_format_precision() {
    let mut ui = ExportUi::default();
    ui.output_path = "/tmp/song.wav".into();
    assert_eq!(ui.bit_depth(), BitDepth::Float32);
    ui.set_format(AudioExportFormat::Flac);
    assert_eq!(ui.output_path, "/tmp/song.flac");
    assert_eq!(ui.bit_depth(), BitDepth::Pcm24);
    ui.set_bit_depth(BitDepth::Pcm16);
    ui.set_format(AudioExportFormat::Wav);
    assert_eq!(ui.to_render_options().bit_depth, BitDepth::Float32);
    ui.set_bit_depth(BitDepth::Pcm24);
    ui.set_format(AudioExportFormat::Flac);
    assert_eq!(ui.to_render_options().bit_depth, BitDepth::Pcm16);
    ui.set_format(AudioExportFormat::Wav);
    assert_eq!(ui.to_render_options().bit_depth, BitDepth::Pcm24);
    ui.set_format(AudioExportFormat::Ogg);
    assert_eq!(ui.output_path, "/tmp/song.ogg");
    ui.set_format(AudioExportFormat::Aac);
    assert_eq!(ui.output_path, "/tmp/song.aac");
}
