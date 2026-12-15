//! Preallocated varispeed sample-playback voice shared by Sampler, Multisampler,
//! Drumkit, and Slicer (03-audio-runtime-spec.md §Sample player / §Slicer).
//! `start` primes both lockstep [`VarispeedReader`]s via `prime_zeros` for zero
//! startup latency; subsequent upward rate steps ramp by `2 / base_taps`.

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::resample::VarispeedReader;

/// Playback-rate clamps for pitch/override/tempo-factor products.
pub const MIN_RATE: f64 = 0.125;
pub const MAX_RATE: f64 = 16.0;
/// Rate-smoother time constant; settles within ~50 samples at 48 kHz.
const RATE_SMOOTHING_MS: f64 = 0.05;
/// End-of-sample click-guard fade duration (2 ms) for non-looped streams.
const END_FADE_SECONDS: f64 = 0.002;
/// Loop-boundary crossfade duration (4 ms) for looped streams.
const LOOP_XFADE_SECONDS: f64 = 0.004;
/// Minimum stream length before applying automatic end-of-sample micro-fade
/// (leaves short synthetic impulse fixtures untouched).
const MIN_END_FADE_STREAM_LEN: u64 = 512;

/// Everything needed to (re)trigger a voice. Control-rate data only.
#[derive(Debug, Clone, Copy)]
pub struct VoiceStart {
    pub note: u8,
    pub rate: f64,
    /// Sample frame index of stream coordinate 0.
    pub base: u64,
    pub stream_len: u64,
    /// Forward loop `[start, end)` in stream coordinates.
    pub loop_region: Option<(u64, u64)>,
    pub reverse: bool,
    /// Velocity/slice-level product applied with the amp envelope.
    pub gain: f32,
    /// Per-voice pan (slicer slice override; 0 otherwise).
    pub pan: f32,
    pub adsr: (f64, f64, f32, f64),
}

/// Bounded rate increase in progress.
#[derive(Debug, Clone, Copy)]
struct RateRamp {
    from: f64,
    to: f64,
    total: u32,
    done: u32,
}

pub struct SampleVoice {
    readers: [VarispeedReader; 2],
    sample_rate: f64,
    base_taps: u64,
    declick_total: u32,
    declick_left: u32,
    carry_l: f32,
    carry_r: f32,
    last_l: f32,
    last_r: f32,
    feed_buf: Vec<f32>,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pub amp: Adsr,
    pub note: u8,
    pub active: bool,
    pub age: u64,
    /// Steal metric (amp level × gain), updated once per block by the host.
    pub level: f32,
    rate: f64,
    target_rate: f64,
    ramp: Option<RateRamp>,
    gain: f32,
    pan: f32,
    base: u64,
    preroll: u64,
    stream_pos: u64,
    stream_len: u64,
    end_fade_frames: u64,
    loop_region: Option<(u64, u64)>,
    loop_xfade: u64,
    pre_loop_xfade: bool,
    xfade_left: u64,
    reverse: bool,
    drained: bool,
}

impl SampleVoice {
    /// Preallocate readers and scratch for `max_block` frames at `quality`. Control thread.
    pub fn with_quality(quality: ResampleQuality, sample_rate: f64, max_block: usize) -> Self {
        let readers = std::array::from_fn(|_| {
            VarispeedReader::with_quality(
                quality,
                MAX_RATE,
                max_block,
                sample_rate,
                RATE_SMOOTHING_MS,
            )
        });
        let base_taps = readers[0].base_taps() as u64;
        let declick_total = (sample_rate * 0.0015).round().max(8.0) as u32;
        Self {
            readers,
            sample_rate,
            base_taps,
            declick_total,
            declick_left: 0,
            carry_l: 0.0,
            carry_r: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            feed_buf: vec![0.0; max_block.max(1)],
            buf_l: vec![0.0; max_block.max(1)],
            buf_r: vec![0.0; max_block.max(1)],
            amp: Adsr::new(sample_rate),
            note: 0,
            active: false,
            age: 0,
            level: 0.0,
            rate: 1.0,
            target_rate: 1.0,
            ramp: None,
            gain: 0.0,
            pan: 0.0,
            base: 0,
            preroll: 0,
            stream_pos: 0,
            stream_len: 0,
            end_fade_frames: 0,
            loop_region: None,
            loop_xfade: 0,
            pre_loop_xfade: false,
            xfade_left: 0,
            reverse: false,
            drained: true,
        }
    }

    pub(crate) fn reset_state(&mut self) {
        self.active = false;
        self.age = 0;
        self.level = 0.0;
        self.declick_left = 0;
        self.carry_l = 0.0;
        self.carry_r = 0.0;
        self.last_l = 0.0;
        self.last_r = 0.0;
        self.amp.reset();
    }

    /// (Re)trigger. Runs inside `process` on note-on: `prime_zeros` primes the
    /// preallocated ring buffer in O(ring) without discarded convolutions.
    pub fn start(&mut self, start: VoiceStart) {
        let target = start.rate.clamp(MIN_RATE, MAX_RATE);
        let preroll = ((self.base_taps as f64) * target.max(1.0)).ceil() as u64;
        for reader in &mut self.readers {
            reader.prime_zeros(preroll, target);
        }
        if self.last_l != 0.0 || self.last_r != 0.0 {
            self.carry_l = self.last_l;
            self.carry_r = self.last_r;
            self.declick_left = self.declick_total;
            self.amp.reset();
        } else {
            self.declick_left = 0;
            self.carry_l = 0.0;
            self.carry_r = 0.0;
        }
        self.preroll = preroll;
        self.rate = target;
        self.ramp = None;
        self.target_rate = target;
        self.gain = start.gain;
        self.pan = start.pan;
        self.base = start.base;
        self.stream_pos = 0;
        self.stream_len = start.stream_len;
        let max_fade = ((256.0 * self.sample_rate / 48_000.0).round() as u64).max(64);
        let loop_region = start
            .loop_region
            .filter(|&(s, e)| s < e && e <= start.stream_len);
        self.loop_region = loop_region;
        self.loop_xfade = match loop_region {
            Some((s, e)) if e - s >= 64 => {
                let want = (self.sample_rate * LOOP_XFADE_SECONDS).round() as u64;
                want.clamp(16, max_fade).min((e - s) / 4)
            }
            _ => 0,
        };
        self.pre_loop_xfade = match loop_region {
            Some((s, e)) => {
                self.loop_xfade > 0
                    && e + self.loop_xfade > start.stream_len
                    && s >= self.loop_xfade
            }
            None => false,
        };
        self.xfade_left = 0;
        self.end_fade_frames =
            if loop_region.is_none() && start.stream_len >= MIN_END_FADE_STREAM_LEN {
                let want = (self.sample_rate * END_FADE_SECONDS * target.max(0.25)).round() as u64;
                want.clamp(16, max_fade).min(start.stream_len / 4)
            } else {
                0
            };
        self.reverse = start.reverse;
        self.drained = start.stream_len == 0;
        let (a, d, s, r) = start.adsr;
        self.amp.set_params(a, d, s, r);
        self.amp.note_on();
        self.note = start.note;
        self.level = start.gain;
        self.active = true;
    }

    /// Control-rate rate update (tempo factor / repitch), applied directly or
    /// through a bounded ramp when expanding the anti-alias kernel.
    #[cfg_attr(not(feature = "instruments-full"), allow(dead_code))]
    pub fn set_rate(&mut self, rate: f64) {
        self.target_rate = rate.clamp(MIN_RATE, MAX_RATE);
        let read_pos = self.readers[0].position();
        let half = (self.base_taps / 2) as f64;
        if self.target_rate > self.rate && half * self.target_rate - 1.0 > read_pos + 1.0 {
            let ramp_per_frame = 1.0 / half;
            let total = ((self.target_rate - self.rate) / ramp_per_frame)
                .ceil()
                .max(1.0) as u32;
            self.ramp = Some(RateRamp {
                from: self.rate,
                to: self.target_rate,
                total,
                done: 0,
            });
        } else {
            self.ramp = None;
            self.rate = self.target_rate;
            for reader in &mut self.readers {
                reader.set_rate(self.rate);
            }
        }
    }

    /// Advance an active ramp after `produced` output frames.
    fn advance_ramp(&mut self, produced: u32) {
        let Some(ramp) = &mut self.ramp else {
            return;
        };
        let (from, to, total) = (ramp.from, ramp.to, ramp.total);
        ramp.done = (ramp.done + produced).min(total);
        let done = ramp.done;
        let t = f64::from(done) / f64::from(total);
        let rate = from + (to - from) * t;
        for reader in &mut self.readers {
            reader.set_rate(rate);
        }
        self.rate = rate;
        if done >= total {
            self.ramp = None;
            self.rate = to;
        }
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn is_drained(&self) -> bool {
        self.drained
    }

    /// Frames of stream content not yet traversed (for tail estimates).
    pub fn remaining_input_frames(&self) -> u64 {
        self.stream_len.saturating_sub(self.stream_pos)
    }

    pub fn has_declick(&self) -> bool {
        self.declick_left > 0
    }

    /// Output frames required to drain the sinc window after stream exhaustion.
    pub fn filter_tail_frames(&self) -> u64 {
        let sinc =
            ((self.base_taps as f64 * 0.5) / self.rate.clamp(MIN_RATE, 1.0)).ceil() as u64 + 4;
        sinc.max(u64::from(self.declick_left))
    }
}

mod pool;
mod render;

pub use pool::SampleVoicePool;
