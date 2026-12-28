use super::*;

#[test]
fn track_and_mixer_stems_export_multiple_formats_and_bit_depths() {
    let dir = out_dir("multi_format_stems");
    let snapshot = multi_track_snapshot();
    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);

    let tracks_dir = dir.join("tracks");
    let mut track_opts = RenderOptions::new(&tracks_dir);
    track_opts.stems = StemMode::Tracks;
    track_opts.sample_rate = Some(176_400);
    track_opts.end = Some(oxitone_render::RenderPoint::Frames(16_385));
    track_opts.tail_seconds = Some(0.0);
    track_opts.format = Some(AudioExportFormat::Flac);
    track_opts.bit_depth = BitDepth::Pcm16;
    track_opts.dither = DitherMode::None;
    track_opts.compression_level = Some(0);
    let track_report = render_audio(&snapshot, &registry, &store, &track_opts).unwrap();
    assert_eq!(track_report.files.len(), 3); // master + trk_lead + trk_bass
    for file in &track_report.files {
        assert_eq!(file.format, AudioExportFormat::Flac);
        assert_eq!(file.sample_rate, 176_400);
        assert_eq!(file.bit_depth, Some(BitDepth::Pcm16));
        assert_eq!(file.dither, Some(DitherMode::None));
        assert_eq!(file.flac_streamable_subset, Some(true));
        assert_eq!(file.target_bitrate_kbps, None);
        let decoded =
            decode_bytes(&std::fs::read(&file.path).unwrap(), SampleFormat::Flac).unwrap();
        assert_eq!(decoded.sample_rate, file.sample_rate);
        assert_eq!(decoded.metadata.source_bit_depth, Some(16));
        assert_eq!(decoded.frames(), 16_385);
    }

    let bus_dir = dir.join("buses");
    let mut bus_opts = RenderOptions::new(&bus_dir);
    bus_opts.stems = StemMode::MixerChannels;
    bus_opts.formats = vec![
        RenderFormatTarget {
            format: AudioExportFormat::Wav,
            path: None,
            bit_depth: Some(WireBitDepth::Float32),
            dither: None,
            bitrate_kbps: None,
            quality: None,
            compression_level: None,
        },
        RenderFormatTarget {
            format: AudioExportFormat::Mp3,
            path: None,
            bit_depth: None,
            dither: None,
            bitrate_kbps: Some(128),
            quality: Some(2.0),
            compression_level: None,
        },
    ];
    let bus_report = render_audio(&snapshot, &registry, &store, &bus_opts).unwrap();
    assert_eq!(bus_report.files.len(), 6); // (master + mix_lead + mix_bass) x 2 formats
    for f in &bus_report.files {
        let is_wav = f.format == AudioExportFormat::Wav;
        assert_eq!(f.flac_streamable_subset, None);
        assert_eq!(f.bit_depth, is_wav.then_some(BitDepth::Float32));
        assert_eq!(f.dither, is_wav.then_some(DitherMode::None));
        // The MP3 quality option selects VBR, superseding the CBR target.
        assert_eq!(f.target_bitrate_kbps, None);
    }
    assert!(bus_report
        .files
        .iter()
        .all(|f| std::path::Path::new(&f.path).exists()));
}
