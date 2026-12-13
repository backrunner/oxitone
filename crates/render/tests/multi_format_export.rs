//! Multi-format offline export, sample-rate compatibility, and stem tests.

mod common;

use common::*;
use oxitone_core::wire::{
    AudioExportFormat, BitDepth as WireBitDepth, Dither as WireDither, ProjectSnapshot,
    RenderFormatTarget, ResampleQuality, SampleFormat,
};
use oxitone_render::{
    builtin_registry, render_audio, BitDepth, DitherMode, RenderOptions, SampleStore, StemMode,
};
use oxitone_samples::decode_bytes;

fn multi_track_snapshot() -> ProjectSnapshot {
    let mut s = base_snapshot();
    s.tracks = vec![
        track("trk_lead", &["chn_lead"], &["pcl_lead"], &[]),
        track("trk_bass", &["chn_bass"], &["pcl_bass"], &[]),
    ];
    s.patterns = vec![
        pattern("pat_lead", (4, 1), vec![note(72, (0, 1), (1, 1), 0.8)]),
        pattern("pat_bass", (4, 1), vec![note(36, (0, 1), (2, 1), 0.9)]),
    ];
    s.pattern_clips = vec![
        pattern_clip("pcl_lead", "pat_lead", "trk_lead", (0, 1), (4, 1)),
        pattern_clip("pcl_bass", "pat_bass", "trk_bass", (0, 1), (4, 1)),
    ];
    s.channels = vec![
        channel("chn_lead", "mix_lead", wavetable_ref(&[]), vec![]),
        channel("chn_bass", "mix_bass", wavetable_ref(&[]), vec![]),
    ];
    s.mixer_channels = vec![
        mixer_channel("mix_lead", vec![], vec![]),
        mixer_channel("mix_bass", vec![], vec![]),
    ];
    s
}

#[test]
fn single_pass_exports_wav_flac_mp3_ogg_and_downsamples_lossy_above_ceiling() {
    let dir = out_dir("multi_format_single_pass");
    let mut snapshot = multi_track_snapshot();
    snapshot.sample_rate = 192_000;

    let mut targets = vec![
        RenderFormatTarget {
            format: AudioExportFormat::Wav,
            path: Some(dir.join("master.wav").display().to_string()),
            bit_depth: Some(WireBitDepth::Pcm24),
            dither: Some(WireDither::Tpdf),
            bitrate_kbps: None,
            quality: None,
            compression_level: None,
        },
        RenderFormatTarget {
            format: AudioExportFormat::Flac,
            path: Some(dir.join("master.flac").display().to_string()),
            bit_depth: Some(WireBitDepth::Pcm16),
            dither: Some(WireDither::Tpdf),
            bitrate_kbps: None,
            quality: None,
            compression_level: Some(6),
        },
        RenderFormatTarget {
            format: AudioExportFormat::Mp3,
            path: Some(dir.join("master.mp3").display().to_string()),
            bit_depth: None,
            dither: None,
            bitrate_kbps: Some(192),
            quality: None,
            compression_level: None,
        },
        RenderFormatTarget {
            format: AudioExportFormat::Ogg,
            path: Some(dir.join("master.ogg").display().to_string()),
            bit_depth: None,
            dither: None,
            bitrate_kbps: None,
            quality: Some(0.6),
            compression_level: None,
        },
    ];
    if cfg!(target_os = "macos") {
        targets.push(RenderFormatTarget {
            format: AudioExportFormat::M4a,
            path: Some(dir.join("master.m4a").display().to_string()),
            bit_depth: None,
            dither: None,
            bitrate_kbps: Some(192),
            quality: None,
            compression_level: None,
        });
        targets.push(RenderFormatTarget {
            format: AudioExportFormat::Aac,
            path: Some(dir.join("master.aac").display().to_string()),
            bit_depth: None,
            dither: None,
            bitrate_kbps: Some(160),
            quality: None,
            compression_level: None,
        });
    }

    let mut opts = RenderOptions::new(dir.join("master.wav"));
    opts.formats = targets.clone();
    opts.resample_quality = Some(ResampleQuality::Sinc512);
    opts.tail_seconds = Some(0.25);

    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);
    let report = render_audio(&snapshot, &registry, &store, &opts).unwrap();
    assert_eq!(report.files.len(), targets.len());

    let wav_rep = report
        .files
        .iter()
        .find(|f| f.format == AudioExportFormat::Wav)
        .unwrap();
    assert_eq!(wav_rep.sample_rate, 192_000);
    let wav_bytes = std::fs::read(&wav_rep.path).unwrap();
    let wav_dec = decode_bytes(&wav_bytes, SampleFormat::Wav).unwrap();
    assert_eq!(wav_dec.sample_rate, 192_000);
    assert_eq!(wav_dec.metadata.source_bit_depth, Some(24));

    let flac_rep = report
        .files
        .iter()
        .find(|f| f.format == AudioExportFormat::Flac)
        .unwrap();
    assert_eq!(flac_rep.sample_rate, 96_000);
    let flac_bytes = std::fs::read(&flac_rep.path).unwrap();
    assert_eq!(&flac_bytes[..4], b"fLaC");
    let flac_dec = decode_bytes(&flac_bytes, SampleFormat::Flac).unwrap();
    assert_eq!(flac_dec.sample_rate, 96_000);

    let mp3_rep = report
        .files
        .iter()
        .find(|f| f.format == AudioExportFormat::Mp3)
        .unwrap();
    assert_eq!(mp3_rep.sample_rate, 48_000);
    let mp3_bytes = std::fs::read(&mp3_rep.path).unwrap();
    let mp3_dec = decode_bytes(&mp3_bytes, SampleFormat::Mp3).unwrap();
    assert_eq!(mp3_dec.sample_rate, 48_000);
    assert!(mp3_dec.channels[0].iter().any(|&x| x.abs() > 0.01));

    let ogg_rep = report
        .files
        .iter()
        .find(|f| f.format == AudioExportFormat::Ogg)
        .unwrap();
    assert_eq!(ogg_rep.sample_rate, 192_000);
    let ogg_bytes = std::fs::read(&ogg_rep.path).unwrap();
    assert_eq!(&ogg_bytes[..4], b"OggS");
    let ogg_dec = decode_bytes(&ogg_bytes, SampleFormat::Ogg).unwrap();
    assert_eq!(ogg_dec.sample_rate, 192_000);
    assert!(ogg_dec.channels[0].iter().any(|&x| x.abs() > 0.01));

    if cfg!(target_os = "macos") {
        let m4a_rep = report
            .files
            .iter()
            .find(|f| f.format == AudioExportFormat::M4a)
            .unwrap();
        assert_eq!(m4a_rep.sample_rate, 48_000);
        let m4a_bytes = std::fs::read(&m4a_rep.path).unwrap();
        assert_eq!(&m4a_bytes[4..8], b"ftyp");
        let m4a_dec = decode_bytes(&m4a_bytes, SampleFormat::M4a).unwrap();
        assert_eq!(m4a_dec.sample_rate, 48_000);

        let aac_rep = report
            .files
            .iter()
            .find(|f| f.format == AudioExportFormat::Aac)
            .unwrap();
        assert_eq!(aac_rep.sample_rate, 48_000);
        let aac_bytes = std::fs::read(&aac_rep.path).unwrap();
        assert!(aac_bytes.len() > 100);
        // ADTS sync word 0xFFF, and round-trip through Symphonia's ADTS reader.
        assert_eq!(aac_bytes[0], 0xFF);
        assert_eq!(aac_bytes[1] & 0xF0, 0xF0);
        let aac_dec = decode_bytes(&aac_bytes, SampleFormat::Aac).unwrap();
        assert_eq!(aac_dec.sample_rate, 48_000);
        assert!(aac_dec.channels[0].iter().any(|&x| x.abs() > 0.01));
        assert_eq!(
            aac_dec.metadata.decoder.as_deref(),
            Some("symphonia 0.6/aac")
        );
        // A truncated last payload must not silently import as a shorter song.
        assert!(decode_bytes(&aac_bytes[..aac_bytes.len() - 1], SampleFormat::Aac).is_err());
    }
}

#[test]
fn mp3_export_flushes_complete_tail_and_roundtrips_gaplessly() {
    let dir = out_dir("mp3_gapless_roundtrip");
    let mut snapshot = multi_track_snapshot();
    snapshot.sample_rate = 48_000;
    // Place a sharp note right near the end of the 4-beat bar (beat 3.75..4.0)
    // so any ~31 ms tail truncation would erase it.
    snapshot.patterns[0]
        .notes
        .push(note(72, (15, 4), (1, 4), 0.9));

    let mp3_path = dir.join("tail_check.mp3");
    let wav_path = dir.join("tail_check.wav");
    let mut opts = RenderOptions::new(&wav_path);
    opts.tail_seconds = Some(0.0);
    opts.formats = vec![
        RenderFormatTarget {
            format: AudioExportFormat::Wav,
            path: Some(wav_path.display().to_string()),
            bit_depth: Some(WireBitDepth::Float32),
            dither: Some(WireDither::None),
            bitrate_kbps: None,
            quality: None,
            compression_level: None,
        },
        RenderFormatTarget {
            format: AudioExportFormat::Mp3,
            path: Some(mp3_path.display().to_string()),
            bit_depth: None,
            dither: None,
            bitrate_kbps: Some(320),
            quality: None,
            compression_level: None,
        },
    ];
    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);
    render_audio(&snapshot, &registry, &store, &opts).unwrap();

    let wav_dec = decode_bytes(&std::fs::read(&wav_path).unwrap(), SampleFormat::Wav).unwrap();
    let mp3_dec = decode_bytes(&std::fs::read(&mp3_path).unwrap(), SampleFormat::Mp3).unwrap();
    let expected = wav_dec.frames();
    // With FlushGap + LAME Info tag + gapless decode, frame count matches exactly
    // (within 1 granule tolerance) and the final 25 ms retains full audio energy.
    assert!(
        mp3_dec.frames().abs_diff(expected) <= 1152,
        "mp3 frames {} vs wav frames {}",
        mp3_dec.frames(),
        expected
    );
    let tail_start = (mp3_dec.channels[0].len()).saturating_sub(1200);
    let tail_peak = mp3_dec.channels[0][tail_start..]
        .iter()
        .map(|s| s.abs())
        .fold(0.0f32, f32::max);
    assert!(
        tail_peak > 0.02,
        "mp3 final 25ms truncated: peak={tail_peak}"
    );
}

#[test]
fn track_and_mixer_stems_export_multiple_formats_and_bit_depths() {
    let dir = out_dir("multi_format_stems");
    let snapshot = multi_track_snapshot();
    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);

    let tracks_dir = dir.join("tracks");
    let mut track_opts = RenderOptions::new(&tracks_dir);
    track_opts.stems = StemMode::Tracks;
    track_opts.format = Some(AudioExportFormat::Flac);
    track_opts.bit_depth = BitDepth::Pcm16;
    track_opts.dither = DitherMode::None;
    track_opts.compression_level = Some(0);
    let track_report = render_audio(&snapshot, &registry, &store, &track_opts).unwrap();
    assert_eq!(track_report.files.len(), 3); // master + trk_lead + trk_bass
    assert!(track_report
        .files
        .iter()
        .all(|f| f.format == AudioExportFormat::Flac && std::path::Path::new(&f.path).exists()));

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
    assert!(bus_report
        .files
        .iter()
        .all(|f| std::path::Path::new(&f.path).exists()));
}
