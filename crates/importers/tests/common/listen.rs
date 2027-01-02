//! Offline renders measured by ear-like means: frequency and silence.

use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use oxitone::{BitDepth, Engine, LoadedProject, RenderOptions};

use super::clips_flp::close;

pub const RATE: u32 = 48_000;

/// Write a one-second recording that plays `tones` in equal parts.
pub fn write_tones(path: &Path, tones: &[f64]) {
    let frames = RATE as usize;
    let mut wav = super::make_sine_wav(0.0, frames);
    for frame in 0..frames {
        let hz = tones[frame * tones.len() / frames];
        let level = (TAU * hz * frame as f64 / f64::from(RATE)).sin() * 16_000.0;
        wav[44 + 2 * frame..46 + 2 * frame].copy_from_slice(&(level as i16).to_le_bytes());
    }
    fs::write(path, wav).unwrap();
}

/// Left channel of an offline render.
pub struct Listener(Vec<f32>);

impl Listener {
    /// Render `project` into `dir` without the master limiter.
    pub fn render(project: &LoadedProject, dir: &Path) -> Self {
        let out = dir.join("render.wav");
        let mut options = RenderOptions::new(out.clone());
        options.bit_depth = BitDepth::Float32;
        options.master_limiter = false;
        options.sample_rate = Some(RATE);
        Engine::new(None)
            .unwrap()
            .render_wav_for_project(project, &options)
            .unwrap();
        let wav = fs::read(out).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let left = wav[data..]
            .chunks_exact(8)
            .map(|frame| f32::from_le_bytes(frame[..4].try_into().unwrap()));
        Self(left.collect())
    }

    /// Mean frequency between two times, from rising zero crossings.
    #[track_caller]
    pub fn assert_hz(&self, from: f64, to: f64, expected: f64) {
        let at = |seconds: f64| (seconds * f64::from(RATE)) as usize;
        let window = &self.0[at(from)..at(to)];
        let crossings = window.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
        close(
            crossings.count() as f64 / (to - from),
            expected,
            expected * 0.02,
        );
    }

    #[track_caller]
    pub fn assert_silent_after(&self, from: f64) {
        let at = (from * f64::from(RATE)) as usize;
        let peak = self.0.iter().skip(at).fold(0.0f32, |p, v| p.max(v.abs()));
        assert!(peak < 1e-3, "expected silence after {from} s, got {peak}");
    }
}
