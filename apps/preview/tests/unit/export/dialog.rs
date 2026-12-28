use super::{rate_notice, report_labels};
use oxitone_core::wire::AudioExportFormat;
use oxitone_render::{BitDepth, DitherMode, RenderFileReport, RenderReport};

#[test]
fn labels_refer_to_the_rendered_master_and_the_pre_encode_levels() {
    let mut report = RenderReport {
        files: vec![],
        graph_latency_frames: 0,
    };
    assert!(report_labels(&report).is_none());
    let master = RenderFileReport {
        path: "master.mp3".into(),
        format: AudioExportFormat::Mp3,
        sample_rate: 48_000,
        bit_depth: None,
        dither: None,
        target_bitrate_kbps: Some(192.0),
        stem: None,
        duration_seconds: 1.0,
        peak_dbfs: -1.8,
        true_peak_dbfs: -1.2,
        integrated_lufs: -9.9,
    };
    report.files.push(master.clone());
    let (label, levels) = report_labels(&report).unwrap();
    assert_eq!(label, "Last export · MP3 · 48000 Hz · 192 kbps target");
    assert_eq!(
        levels,
        "Before encoding · Peak -1.8 dBFS · True peak -1.2 dBTP · -9.9 LUFS"
    );

    report.files.insert(
        0,
        RenderFileReport {
            path: "bass.mp3".into(),
            stem: Some("bass".into()),
            peak_dbfs: -15.0,
            ..master
        },
    );
    let (label, master_levels) = report_labels(&report).unwrap();
    assert_eq!(
        label,
        "Last export · 2 files · MP3 master · 48000 Hz · 192 kbps target"
    );
    assert_eq!(levels, master_levels);

    report.files[1].target_bitrate_kbps = None;
    assert!(report_labels(&report).unwrap().0.ends_with(" · VBR"));
    report.files[1].format = AudioExportFormat::Wav;
    report.files[1].bit_depth = Some(BitDepth::Float32);
    report.files[1].dither = Some(DitherMode::None);
    assert!(report_labels(&report)
        .unwrap()
        .0
        .ends_with(" · 32-bit float"));
    report.files[1].format = AudioExportFormat::Flac;
    report.files[1].bit_depth = Some(BitDepth::Pcm24);
    report.files[1].dither = Some(DitherMode::Tpdf);
    assert!(report_labels(&report)
        .unwrap()
        .0
        .ends_with(" · 24-bit · TPDF"));
}

#[test]
fn show_the_file_clock_before_export_when_the_encoder_changes_rate() {
    use AudioExportFormat::*;
    for (format, rate, expected) in [
        (Mp3, 96_000, "MP3 output · 48000 Hz"),
        (Aac, 88_200, "AAC output · 44100 Hz"),
        (M4a, 176_400, "M4A output · 44100 Hz"),
        (Mp3, 33_333, "MP3 output · 44100 Hz"),
        (Ogg, 384_000, "OGG output · 192000 Hz"),
    ] {
        assert_eq!(rate_notice(format, rate).as_deref(), Some(expected));
    }
    for (format, rate) in [
        (Wav, 384_000),
        (Flac, 352_800),
        (Ogg, 192_000),
        (Mp3, 44_100),
    ] {
        assert_eq!(rate_notice(format, rate), None);
    }
}
