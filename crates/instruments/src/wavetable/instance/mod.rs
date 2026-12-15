//! WavetableSynth plugin instance: 64-voice pool with quietest-then-oldest
//! stealing, poly/mono/legato voice modes with glide, and block-split
//! sample-accurate parameter application. `process` is allocation-free.

pub(super) mod arpeggiator;
mod control;
pub(super) mod expression;
mod processing;
mod quality;
mod trigger;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::modulation::{matrix, Motion};
use super::params as p;
use super::state::Config;
use super::voice::{Voice, VoiceContext};
use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_dsp::oscillator::Wavetable;
use oxitone_dsp::voice::VoicePool;
use quality::Decimator;

const MAX_VOICES: usize = 64;
pub(super) const TABLE_LEN: usize = 2048;
/// Ten octaves of harmonics, 1024 down to 1, at three mip levels per octave.
pub(super) const TABLE_LEVELS: usize = 10 * oxitone_dsp::oscillator::LEVELS_PER_OCTAVE + 1;
const MAX_HELD: usize = 16;
/// One-pole smoothing time for level/pan/mix/cutoff/resonance.
const SMOOTH_MS: f64 = 5.0;

pub struct WavetableSynthInstance {
    sample_rate: f64,
    max_block: usize,
    config: Config,
    midi: expression::Midi,
    arp: arpeggiator::Clock,
    input_channel: u8,
    held_channels: [u8; MAX_HELD],
    custom: [Vec<Wavetable>; 3],
    decimator: Option<Decimator>,
    remaining: u64,
    tables: Arc<Vec<Wavetable>>,
    values: Vec<f64>,
    pool: VoicePool<Voice, MAX_VOICES>,
    level: OnePoleSmoother,
    pan: OnePoleSmoother,
    mix: OnePoleSmoother,
    cutoff: OnePoleSmoother,
    resonance: OnePoleSmoother,
    mix_env: Vec<f32>,
    cutoff_curve: Vec<f32>,
    resonance_curve: Vec<f32>,
    held: [u8; MAX_HELD],
    held_count: usize,
    mono_slot: Option<usize>,
    note_sequence: u32,
}

impl WavetableSynthInstance {
    pub fn new(sample_rate: f64, max_block: usize, values: Vec<f64>) -> Self {
        Self::configured(sample_rate, max_block, values, Config::default())
    }

    pub(super) fn configured(
        sample_rate: f64,
        max_block: usize,
        values: Vec<f64>,
        config: Config,
    ) -> Self {
        let sample_rate = sample_rate * config.factor as f64;
        let decimator = Decimator::new(config.factor, max_block);
        let max_block = max_block * config.factor;
        let mut instance = Self {
            midi: expression::Midi::new(),
            arp: Default::default(),
            input_channel: expression::SCORE,
            held_channels: [expression::SCORE; MAX_HELD],
            decimator,
            remaining: 0,
            custom: config.build(sample_rate),
            config,
            sample_rate,
            max_block,
            tables: Self::build_tables(sample_rate),
            values,
            pool: VoicePool::new(),
            level: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            pan: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            mix: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            cutoff: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            resonance: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            mix_env: vec![0.0; max_block],
            cutoff_curve: vec![0.0; max_block],
            resonance_curve: vec![0.0; max_block],
            held: [0; MAX_HELD],
            held_count: 0,
            mono_slot: None,
            note_sequence: 0,
        };
        instance.fix_voice_sample_rates();
        instance.snap_smoothers();
        instance
    }

    /// Mip tables depend only on the sample rate and the fixed built-in
    /// base cycles, so all instances at one rate share a single
    /// (control-thread) cached set — the naive DFT build is O(N²) per kind.
    pub(super) fn build_tables(sample_rate: f64) -> Arc<Vec<Wavetable>> {
        static CACHE: OnceLock<Mutex<BTreeMap<u64, Arc<Vec<Wavetable>>>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
        cache
            .lock()
            .expect("wavetable table cache poisoned")
            .entry(sample_rate.to_bits())
            .or_insert_with(|| {
                Arc::new(
                    (0..p::WAVETABLE_COUNT)
                        .map(|kind| {
                            Wavetable::from_partials(
                                &super::banks::cycle_partials(kind, TABLE_LEN / 2),
                                TABLE_LEN,
                                TABLE_LEVELS,
                                sample_rate,
                            )
                        })
                        .chain(super::banks::build(sample_rate))
                        .collect(),
                )
            })
            .clone()
    }

    /// `VoicePool` builds voices via `Default`; point their envelopes at the
    /// actual sample rate.
    fn fix_voice_sample_rates(&mut self) {
        for i in 0..self.pool.capacity() {
            let voice = &mut self.pool.slot_mut(i).voice;
            for (osc, layer) in [&mut voice.osc_a, &mut voice.osc_b, &mut voice.osc_c]
                .into_iter()
                .zip(&self.config.layers)
            {
                if layer.audio.is_some() {
                    osc.cursors
                        .resize_with(oxitone_dsp::unison::MAX_UNISON, Default::default);
                }
            }
            voice.set_sample_rate(self.sample_rate);
        }
    }

    fn snap_smoothers(&mut self) {
        self.level.snap(self.values[p::LEVEL] as f32);
        self.pan.snap(self.values[p::PAN] as f32);
        self.mix.snap(self.values[p::OSC_MIX] as f32);
        self.cutoff.snap(self.values[p::FILTER_CUTOFF] as f32);
        self.resonance.snap(self.values[p::FILTER_RESONANCE] as f32);
    }

    #[cfg(test)]
    pub(crate) fn active_voice_count(&self) -> usize {
        self.pool.active_count()
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32], bpm: f64) {
        let frames = out_l.len();
        crate::synth_gain::fill_curve(&mut self.mix, &mut self.mix_env[..frames]);
        crate::synth_gain::fill_curve(&mut self.cutoff, &mut self.cutoff_curve[..frames]);
        crate::synth_gain::fill_curve(&mut self.resonance, &mut self.resonance_curve[..frames]);
        let filter_kind = match self.values[p::FILTER_TYPE] as usize {
            p::FILTER_HIGHPASS => Some(BiquadKind::Highpass),
            p::FILTER_BANDPASS => Some(BiquadKind::Bandpass),
            p::FILTER_OFF => None,
            kind => {
                debug_assert_eq!(kind, p::FILTER_LOWPASS);
                Some(BiquadKind::Lowpass)
            }
        };
        let mut motion = Motion::from_values(&self.values, self.sample_rate);
        let mut advanced = matrix::Advanced::new(&self.values, self.sample_rate, bpm);
        advanced.enabled |= self.config.extended;
        motion.enabled |= advanced.uses_lfo1;
        let ctx = VoiceContext {
            config: &self.config,
            table_a: &self.tables[self.values[p::OSC_A_WAVETABLE] as usize],
            table_b: &self.tables[self.values[p::OSC_B_WAVETABLE] as usize],
            morph_a: &self.tables[self.values[p::OSC_A_MORPH_TO] as usize],
            morph_b: &self.tables[self.values[p::OSC_B_MORPH_TO] as usize],
            motion,
            advanced,
            tables: &self.tables,
            custom: &self.custom,
            sub_wave: self.values[matrix::SUB_WAVE] as usize,
            mix: &self.mix_env[..frames],
            cutoff_curve: &self.cutoff_curve[..frames],
            resonance_curve: &self.resonance_curve[..frames],
            filter_kind,
            fenv_amount_semis: self.values[p::FILTER_ENV_AMOUNT],
            sample_rate: self.sample_rate,
        };
        for i in 0..self.pool.capacity() {
            if !self.pool.slot(i).is_active() {
                continue;
            }
            let voice = &mut self.pool.slot_mut(i).voice;
            voice.render(out_l, out_r, &ctx);
            let level = voice.amp.level() * voice.velocity;
            let still_active = voice.amp.is_active() || voice.has_declick();
            if !still_active {
                voice.clear_declick();
            }
            self.pool.update_level(i, level);
            if !still_active {
                self.pool.release(i);
                if self.mono_slot == Some(i) {
                    self.mono_slot = None;
                }
            }
        }
        // Global level/pan after the voice sum. `pan` is a stereo balance
        // here (unity gain at center); per-voice/unison pans already placed
        // the mono material with the equal-power law.
        crate::synth_gain::apply_output(&mut self.level, &mut self.pan, out_l, out_r);
    }
}
