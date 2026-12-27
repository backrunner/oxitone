//! Control-thread sample import plus streaming file encoding and publication.
use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};
use oxitone_core::{
    wire::{CacheSampleRequest, InspectSampleRequest},
    PROTOCOL_VERSION,
};
use oxitone_render::{render_wav::BitDepth, wav::WavWriter};
use oxitone_samples::{cache_sample, inspect_sample};
use std::hint::black_box;

fn sample_import(c: &mut Criterion) {
    let directory =
        std::env::temp_dir().join(format!("oxitone-import-bench-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut group = c.benchmark_group("samples/inspect");
    for (name, seconds, depth) in [
        ("stereo_pcm16_1s", 1, BitDepth::Pcm16),
        ("stereo_float32_10s", 10, BitDepth::Float32),
    ] {
        let path = directory.join(format!("{name}.wav"));
        let frames = 48000 * seconds;
        let audio: Vec<f32> = (0..frames)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / 48000.0).sin() * 0.5)
            .collect();
        let mut writer = WavWriter::create(&path, 48000, depth, None, 128).unwrap();
        for chunk in audio.chunks(128) {
            writer.write_block(chunk, chunk).unwrap();
        }
        writer.finish().unwrap();
        let request = InspectSampleRequest {
            protocol_version: PROTOCOL_VERSION.into(),
            path: path.display().to_string(),
        };
        assert_eq!(inspect_sample(&request).unwrap().frames, frames as u64);
        group.throughput(Throughput::Bytes(std::fs::metadata(&path).unwrap().len()));
        group.bench_function(name, |b| {
            b.iter(|| black_box(inspect_sample(black_box(&request)).unwrap()));
        });
    }
    for bits in [16, 24, 32] {
        let path = directory.join(format!("stereo_{bits}.flac"));
        let scale = f64::from(1u32 << (bits - 1)) * 0.8;
        let [left, right] = [998.0, 1592.0].map(|hz| {
            (0..48_000)
                .map(|i| {
                    let phase = std::f64::consts::TAU * hz * f64::from(i) / 48_000.0;
                    (phase.sin() * scale).round() as i32
                })
                .collect::<Vec<_>>()
        });
        let mut encoder = rusty_flac::Encoder::new(48_000, 2, bits).unwrap();
        encoder.push_planar(&[&left, &right]).unwrap();
        std::fs::write(&path, encoder.finish()).unwrap();
        let request = InspectSampleRequest {
            protocol_version: PROTOCOL_VERSION.into(),
            path: path.display().to_string(),
        };
        let info = inspect_sample(&request).unwrap();
        assert_eq!(info.frames, 48_000);
        assert_eq!(info.source_bit_depth, Some(bits as u8));
        group.throughput(Throughput::Elements(48_000));
        group.bench_function(format!("stereo_flac{bits}_1s"), |b| {
            b.iter(|| black_box(inspect_sample(black_box(&request)).unwrap()));
        });
    }
    group.finish();
    let request = CacheSampleRequest {
        protocol_version: PROTOCOL_VERSION.into(),
        path: directory.join("stereo_pcm16_1s.wav").display().to_string(),
        cache_dir: directory.join("assets").display().to_string(),
    };
    let cached = cache_sample(&request).unwrap();
    let mut group = c.benchmark_group("samples/cache");
    group.throughput(Throughput::Elements(48000));
    group.bench_function("stereo_pcm16_1s_reuse", |b| {
        b.iter(|| black_box(cache_sample(black_box(&request)).unwrap()));
    });
    group.bench_function("stereo_pcm16_1s_publish", |b| {
        b.iter_batched(
            || {
                std::fs::remove_file(&cached.path).unwrap();
            },
            |()| black_box(cache_sample(black_box(&request)).unwrap()),
            BatchSize::PerIteration,
        );
    });
    group.finish();
    std::fs::remove_dir_all(directory).unwrap();
}

// Shared control-thread encoder, including page finalization and publication.
fn sample_ogg(c: &mut Criterion) {
    use oxitone_core::wire::EncodeOggVorbisRequest;
    use oxitone_samples::encode_ogg_vorbis;

    let directory = std::env::temp_dir().join(format!("oxitone-ogg-bench-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("source.wav");
    let mut group = c.benchmark_group("samples/encode_ogg");
    for rate in [8000, 48000, 192000] {
        let [l, r] = [998.0, 1592.0].map(|hz| {
            (0..rate)
                .map(|i| {
                    (std::f64::consts::TAU * hz * f64::from(i) / f64::from(rate)).sin() as f32
                        * 0.25
                })
                .collect::<Vec<_>>()
        });
        let mut writer = WavWriter::create(&path, rate, BitDepth::Float32, None, 128).unwrap();
        for (l, r) in l.chunks(128).zip(r.chunks(128)) {
            writer.write_block(l, r).unwrap();
        }
        writer.finish().unwrap();
        let request = EncodeOggVorbisRequest {
            protocol_version: PROTOCOL_VERSION.into(),
            path: path.display().to_string(),
            output: directory.join("out.ogg").display().to_string(),
            quality: Some(0.5),
            start_frame: None,
            frames: None,
        };
        assert_eq!(encode_ogg_vorbis(&request).unwrap().frames, u64::from(rate));
        group.throughput(Throughput::Elements(u64::from(rate)));
        group.bench_function(format!("stereo_float32_1s_{rate}"), |b| {
            b.iter(|| black_box(encode_ogg_vorbis(black_box(&request)).unwrap()));
        });
    }
    group.finish();
    std::fs::remove_dir_all(directory).unwrap();
}

fn sample_flac(c: &mut Criterion) {
    use oxitone_core::wire::AudioExportFormat;
    use oxitone_render::export::{ExportSink, SinkConfig};
    let directory = std::env::temp_dir().join(format!("oxitone-flac-bench-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("master.flac");
    let mut group = c.benchmark_group("samples/encode_flac");
    for rate in [48_000, 192_000, 384_000] {
        let [left, right] = [998.0, 1592.0].map(|hz| {
            (0..rate)
                .map(|i| {
                    let phase = std::f64::consts::TAU * hz * f64::from(i) / f64::from(rate);
                    (phase.sin() * 0.8) as f32
                })
                .collect::<Vec<_>>()
        });
        let config = SinkConfig {
            format: AudioExportFormat::Flac,
            sample_rate: rate,
            wav_depth: BitDepth::Pcm24,
            compression_level: Some(5),
            dither_seed: Some(317),
            max_block: 128,
            bitrate_kbps: None,
            quality: None,
            serial: 0,
        };
        let encode = || {
            let mut sink = ExportSink::create(&path, &config).unwrap();
            for (l, r) in left
                .chunks(config.max_block)
                .zip(right.chunks(config.max_block))
            {
                sink.write_block(l, r).unwrap();
            }
            sink.finish().unwrap()
        };
        assert_eq!(encode(), u64::from(rate));
        let (info, _) = rusty_flac::decode_verified(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(info.sample_rate, rate);
        assert_eq!(info.bits_per_sample, 24);
        group.throughput(Throughput::Elements(u64::from(rate)));
        group.bench_function(format!("stereo_pcm24_1s_{rate}"), |b| {
            b.iter(|| black_box(encode()));
        });
    }
    group.finish();
    std::fs::remove_dir_all(directory).unwrap();
}

criterion_group!(benches, sample_import, sample_ogg, sample_flac);
criterion_main!(benches);
