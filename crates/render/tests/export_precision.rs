//! Cross-check the PCM that was actually written, including every stem.
mod common;
use common::*;
use oxitone_core::wire::{
    AudioExportFormat as Format, BitDepth as Depth, Dither, ProjectSnapshot, RenderFormatTarget,
    SampleFormat,
};
use oxitone_render::{
    builtin_registry, render_audio,
    transport::RangePoint,
    wav::{WavBitDepth, WavWriter},
    RenderOptions, SampleStore, StemMode,
};
use oxitone_samples::decode_bytes;
use std::{collections::BTreeSet, io::Cursor, path::Path};

fn project() -> ProjectSnapshot {
    let mut s = base_snapshot();
    s.tracks = vec![
        track("trk_Lead", &["chn_lead"], &["pcl_lead"], &[]),
        track("trk_lead", &["chn_bass"], &["pcl_bass"], &[]),
    ];
    s.patterns = vec![
        pattern("pat_a", (1, 1), vec![note(60, (0, 1), (1, 1), 0.77)]),
        pattern("pat_b", (1, 1), vec![note(41, (0, 1), (1, 1), 0.63)]),
    ];
    s.pattern_clips = vec![
        pattern_clip("pcl_lead", "pat_a", "trk_Lead", (0, 1), (1, 1)),
        pattern_clip("pcl_bass", "pat_b", "trk_lead", (0, 1), (1, 1)),
    ];
    s.channels = vec![
        channel("chn_lead", "mix_A", wavetable_ref(&[]), vec![]),
        channel("chn_bass", "mix_a", wavetable_ref(&[]), vec![]),
    ];
    s.mixer_channels = vec![
        mixer_channel("mix_A", vec![], vec![]),
        mixer_channel("mix_a", vec![], vec![]),
    ];
    s
}

fn target(format: Format, depth: Depth) -> RenderFormatTarget {
    RenderFormatTarget {
        format,
        path: None,
        bit_depth: Some(depth),
        dither: Some(Dither::None),
        bitrate_kbps: None,
        quality: None,
        compression_level: None,
    }
}

fn options(name: &str) -> RenderOptions {
    let mut options = RenderOptions::new(out_dir(name));
    options.start = Some(RangePoint::Frames(0));
    options.end = Some(RangePoint::Frames(2051));
    options
}

#[test]
fn a_single_track_target_keeps_its_depth_and_dither() {
    let mut opts = options("precision_single_track");
    opts.stems = StemMode::Tracks;
    opts.formats = vec![target(Format::Wav, Depth::Pcm16)];
    let mut snapshot = project();
    for pattern in &mut snapshot.patterns {
        pattern.notes.clear();
    }
    let report = render_audio(
        &snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &opts,
    )
    .unwrap();
    assert_eq!(report.files.len(), 3);
    for f in report.files {
        let decoded = decode_bytes(&std::fs::read(&f.path).unwrap(), SampleFormat::Wav).unwrap();
        assert_eq!(decoded.metadata.source_bit_depth, Some(16), "{}", f.path);
        assert!(decoded.channels.iter().flatten().all(|&v| v == 0.0));
    }
}

#[test]
fn silent_stems_get_independent_repeatable_dither() {
    let mut snapshot = project();
    for pattern in &mut snapshot.patterns {
        pattern.notes.clear();
    }
    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);
    for mode in [StemMode::Tracks, StemMode::MixerChannels] {
        let mut opts = options(&format!("stem_dither_{mode:?}"));
        opts.stems = mode;
        let mut wav = target(Format::Wav, Depth::Pcm16);
        wav.dither = Some(Dither::Tpdf);
        opts.formats = vec![wav];
        let render = || {
            render_audio(&snapshot, &registry, &store, &opts)
                .unwrap()
                .files
                .into_iter()
                .map(|file| std::fs::read(file.path).unwrap())
                .collect::<Vec<_>>()
        };
        let first = render();
        assert_eq!(first, render());
        assert_eq!(first.iter().collect::<BTreeSet<_>>().len(), 3);
        for bytes in first {
            let audio = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
            assert!(audio.channels.iter().flatten().any(|&v| v != 0.));
            assert!(audio
                .channels
                .iter()
                .flatten()
                .all(|&v| v.abs() <= 1. / 32768.));
        }
    }
}

#[test]
fn stems_are_distinct_across_depths_and_case_insensitive_names() {
    for mode in [StemMode::Tracks, StemMode::MixerChannels] {
        let mut opts = options(&format!("precision_{mode:?}"));
        opts.stems = mode;
        opts.formats = [Depth::Pcm16, Depth::Pcm24, Depth::Float32]
            .map(|depth| target(Format::Wav, depth))
            .to_vec();
        let report = render_audio(
            &project(),
            &builtin_registry().unwrap(),
            &SampleStore::new(None),
            &opts,
        )
        .unwrap();
        let mut names = BTreeSet::new();
        let mut depths = std::collections::BTreeMap::<_, Vec<_>>::new();
        assert_eq!(report.files.len(), 9);
        for file in report.files {
            assert!(
                names.insert(file.path.to_lowercase()),
                "duplicate {}",
                file.path
            );
            let pcm = decode_bytes(&std::fs::read(file.path).unwrap(), SampleFormat::Wav).unwrap();
            assert_eq!(pcm.frames(), 2051);
            assert!(pcm.channels[0].iter().any(|v| v.abs() > 0.001));
            depths
                .entry(file.stem)
                .or_default()
                .push(pcm.metadata.source_bit_depth.unwrap());
        }
        assert_eq!(depths.len(), 3);
        for values in depths.values() {
            assert_eq!(values, &[16, 24, 32]);
        }
    }
}

#[test]
fn explicit_paths_avoid_existing_numbered_variants() {
    let mut opts = options("precision_explicit");
    for name in ["out.wav", "out_2.wav", "out.wav", "Out.wav"] {
        let mut t = target(Format::Wav, Depth::Float32);
        t.path = Some(opts.path.join(name).display().to_string());
        opts.formats.push(t);
    }
    let report = render_audio(
        &project(),
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &opts,
    )
    .unwrap();
    assert_eq!(
        report
            .files
            .iter()
            .map(|f| f.path.to_lowercase())
            .collect::<BTreeSet<_>>()
            .len(),
        4
    );
}

#[test]
fn integer_wav_and_flac_are_sample_exact_without_dither() {
    let registry = builtin_registry().unwrap();
    for rate in [44_100, 48_000, 96_000] {
        let mut opts = options("precision_lossless");
        opts.path = opts.path.join(format!("master{rate}"));
        opts.sample_rate = Some(rate);
        for d in [Depth::Pcm16, Depth::Pcm24] {
            opts.formats
                .extend([target(Format::Wav, d), target(Format::Flac, d)]);
        }
        let report = render_audio(&project(), &registry, &SampleStore::new(None), &opts).unwrap();
        assert_eq!(report.files.len(), 4);
        for (files, bits) in report.files.as_chunks::<2>().0.iter().zip([16, 24]) {
            let a =
                decode_bytes(&std::fs::read(&files[0].path).unwrap(), SampleFormat::Wav).unwrap();
            let b =
                decode_bytes(&std::fs::read(&files[1].path).unwrap(), SampleFormat::Flac).unwrap();
            for pcm in [&a, &b] {
                assert_eq!(pcm.frames(), 2051);
                assert_eq!(pcm.sample_rate, rate);
                assert_eq!(pcm.metadata.source_bit_depth, Some(bits));
            }
            for (i, (&x, &y)) in a
                .channels
                .iter()
                .flatten()
                .zip(b.channels.iter().flatten())
                .enumerate()
            {
                assert_eq!(x, y, "{bits} bit {rate} Hz sample {i}");
            }
        }
    }
}

#[test]
fn float_wav_keeps_headroom_and_quiet_pcm_unchanged_with_or_without_dither() {
    let input = [-1.5, -0.0, 2f32.powi(-37), 1.75];
    let mut previous = None;
    for seed in [Some(1), None] {
        let mut wav = WavWriter::from_writer(
            Cursor::new(Vec::new()),
            Path::new("pcm.wav"),
            192_000,
            WavBitDepth::Float32,
            seed,
            4,
        )
        .unwrap();
        wav.write_block(&input, &input).unwrap();
        let bytes = wav.into_inner().unwrap().into_inner();
        let pcm = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
        assert_eq!(pcm.channels[0], input);
        if let Some(first) = previous {
            assert_eq!(bytes, first);
        }
        previous = Some(bytes);
    }
}

#[test]
fn invalid_wav_blocks_do_not_change_the_output_or_dither_sequence() {
    let mut wav = WavWriter::from_writer(
        Cursor::new(Vec::new()),
        Path::new("pcm.wav"),
        48_000,
        WavBitDepth::Pcm24,
        Some(7),
        4,
    )
    .unwrap();
    assert!(wav.write_block(&[0.; 2], &[0.]).is_err());
    assert!(wav.write_block(&[1., 0.], &[0., f32::NAN]).is_err());
    assert_eq!(wav.frames(), 0);
    wav.write_block(&[0.; 4], &[0.; 4]).unwrap();
    let mut clean = WavWriter::from_writer(
        Cursor::new(Vec::new()),
        Path::new("pcm.wav"),
        48_000,
        WavBitDepth::Pcm24,
        Some(7),
        4,
    )
    .unwrap();
    clean.write_block(&[0.; 4], &[0.; 4]).unwrap();
    assert_eq!(
        wav.into_inner().unwrap().into_inner(),
        clean.into_inner().unwrap().into_inner()
    );
}
