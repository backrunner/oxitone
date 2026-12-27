use super::report_labels;
use oxitone_core::wire::AudioExportFormat;
use oxitone_render::{RenderFileReport, RenderReport};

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
        stem: None,
        duration_seconds: 1.0,
        peak_dbfs: -1.8,
        true_peak_dbfs: -1.2,
        integrated_lufs: -9.9,
    };
    report.files.push(master.clone());
    let (label, levels) = report_labels(&report).unwrap();
    assert_eq!(label, "Last export · MP3 · 48000 Hz");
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
    assert_eq!(label, "Last export · 2 files · MP3 master · 48000 Hz");
    assert_eq!(levels, master_levels);
}
