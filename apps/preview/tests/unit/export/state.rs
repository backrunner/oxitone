use super::*;

#[test]
fn format_switch_updates_extension_and_clamps_flac_float() {
    let mut ui = ExportUi::default();
    ui.output_path = "/tmp/song.wav".into();
    ui.bit_depth = BitDepth::Float32;
    ui.set_format(AudioExportFormat::Flac);
    assert_eq!(ui.output_path, "/tmp/song.flac");
    assert_eq!(ui.bit_depth, BitDepth::Pcm24);
    ui.set_format(AudioExportFormat::Ogg);
    assert_eq!(ui.output_path, "/tmp/song.ogg");
    ui.set_format(AudioExportFormat::Aac);
    assert_eq!(ui.output_path, "/tmp/song.aac");
}
