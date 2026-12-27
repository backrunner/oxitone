use super::*;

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
