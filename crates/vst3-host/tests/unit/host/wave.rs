use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static SERIAL: AtomicU64 = AtomicU64::new(0);
struct Directory(std::path::PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "oxitone-vst3-wave-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn input(dir: &Directory, channels: u16, samples: &[f32]) -> std::path::PathBuf {
    let path = dir.0.join("input.wav");
    let mut writer = WavWriter::create(
        &path,
        WavSpec {
            channels,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
    )
    .unwrap();
    for sample in samples {
        writer.write_sample(*sample).unwrap();
    }
    writer.finalize().unwrap();
    path
}
#[test]
fn mono_is_duplicated_and_stereo_is_averaged_for_mono_input() {
    let dir = Directory::new();
    let path = input(&dir, 1, &[0.25, -0.5]);
    let pcm = Input::open(&path, 48000).unwrap();
    let mut channels = vec![vec![9.; 4]; 2];
    pcm.fill(&mut channels, 0, 4);
    assert_eq!(channels, vec![vec![0.25, -0.5, 0., 0.]; 2]);
    let path = input(&dir, 2, &[0.5, 0., -0.5, 0.5]);
    let pcm = Input::open(&path, 48000).unwrap();
    let mut channels = vec![vec![0.; 2]];
    pcm.fill(&mut channels, 0, 2);
    assert_eq!(channels[0], [0.25, 0.]);
}
#[test]
fn rejects_rate_mismatch_nonfinite_input_and_output_overwrite() {
    let dir = Directory::new();
    let path = input(&dir, 1, &[0.1]);
    assert!(Input::open(&path, 44100).is_err());
    assert!(Output::create(&path, 48000).is_err());
    let path = input(&dir, 1, &[f32::NAN]);
    assert!(Input::open(&path, 48000).is_err());
}

#[test]
fn large_finite_stereo_samples_do_not_overflow_in_mono() {
    let dir = Directory::new();
    let path = input(&dir, 2, &[f32::MAX, f32::MAX, 1.5, 1.5]);
    let pcm = Input::open(&path, 48_000).unwrap();
    let mut mono = vec![vec![0.; 2]];
    pcm.fill(&mut mono, 0, 2);
    assert_eq!(mono[0], [f32::MAX, 1.5]);
}

#[test]
fn float64_and_extensible_pcm_follow_the_project_decoder() {
    let dir = Directory::new();
    let path = dir.0.join("pcm.wav");
    for float in [true, false] {
        let width = if float { 8u16 } else { 4 };
        let mut fmt = vec![];
        fmt.extend_from_slice(&0xfffeu16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&96_000u32.to_le_bytes());
        fmt.extend_from_slice(&(96_000 * u32::from(width)).to_le_bytes());
        fmt.extend_from_slice(&width.to_le_bytes());
        fmt.extend_from_slice(&(width * 8).to_le_bytes());
        fmt.extend_from_slice(&22u16.to_le_bytes());
        fmt.extend_from_slice(&(if float { 64u16 } else { 24 }).to_le_bytes());
        fmt.extend_from_slice(&4u32.to_le_bytes());
        fmt.extend_from_slice(&[
            if float { 3 } else { 1 },
            0,
            0,
            0,
            0,
            0,
            16,
            0,
            128,
            0,
            0,
            170,
            0,
            56,
            155,
            113,
        ]);
        let data: Vec<u8> = if float {
            [1.5f64, 2f64.powi(-41)]
                .into_iter()
                .flat_map(f64::to_le_bytes)
                .collect()
        } else {
            [0x400000ff_i32, 0x000001ff]
                .into_iter()
                .flat_map(i32::to_le_bytes)
                .collect()
        };
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(20 + fmt.len() as u32 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        wav.extend_from_slice(&fmt);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        std::fs::write(&path, wav).unwrap();
        let pcm = Input::open(&path, 96_000).unwrap();
        let mut mono = vec![vec![0.; 2]];
        pcm.fill(&mut mono, 0, 2);
        let expected = if float {
            [1.5, 2f32.powi(-41)]
        } else {
            [0.5, 2f32.powi(-23)]
        };
        assert_eq!(mono[0], expected);
    }
}

#[cfg(unix)]
#[test]
fn rejects_a_named_pipe_without_waiting_for_a_writer() {
    let dir = Directory::new();
    let path = dir.0.join("input.wav");
    assert!(std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .unwrap()
        .success());
    assert!(matches!(Input::open(&path, 48000), Err(e) if e.code == "AssetUnavailable"));
}
