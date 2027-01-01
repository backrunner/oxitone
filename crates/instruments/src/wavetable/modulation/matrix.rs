//! Fixed-size modulation matrix and oscillator controls. No runtime lookup/allocation.
use crate::params::{enum_spec, seconds, spec, stepped_continuous};
use crate::wavetable::{banks, params, voice::filters};
use oxitone_core::wire::{
    ParameterMapping as Map, ParameterSmoothing as Smooth, ParameterSpec, ParameterUnit as Unit,
};

pub const START: usize = 46;
pub const BANK_A: usize = START;
pub const WARP_MODE_A: usize = START + 1;
pub const WARP_A: usize = START + 2;
pub const BANK_B: usize = START + 3;
pub const WARP_MODE_B: usize = START + 4;
pub const WARP_B: usize = START + 5;
pub const FM: usize = START + 6;
pub const RING: usize = START + 7;
pub const LFO2: usize = START + 8;
pub const ENV: usize = START + 11;
pub const CURVES: usize = START + 15;
pub const MACROS: usize = START + 24;
pub const ROUTES: usize = START + 28;
pub const OCTAVE_A: usize = ROUTES + 8 * 4;
pub const OCTAVE_B: usize = OCTAVE_A + 1;
pub const SUB_WAVE: usize = OCTAVE_A + 2;
pub const LEVEL_A: usize = OCTAVE_A + 3;
pub const LEVEL_B: usize = OCTAVE_A + 4;
const EXTRA_ROUTES: usize = OCTAVE_A + 5;
pub const OSC_C: usize = EXTRA_ROUTES + 8 * 4;
pub const FILTER2: usize = OSC_C + 14;
pub const LFO3: usize = FILTER2 + 5;
pub const LFO4: usize = LFO3 + super::curves::SIZE;
pub const COUNT: usize = LFO4 + super::curves::SIZE;
pub const TARGETS: usize = 27;
pub type Modulation = [f32; TARGETS];

pub fn parameters() -> Vec<ParameterSpec> {
    let normalized = |id: &str, label: &str| stepped_continuous(id, label, 0., 1., 0.);
    let bipolar = |id: &str, label: &str| {
        spec(
            id,
            label,
            Unit::Normalized,
            -1.,
            1.,
            0.,
            Smooth::None,
            Map::Bipolar,
        )
    };
    let mut result = Vec::new();
    for osc in ["oscA", "oscB"] {
        result.extend([
            enum_spec(
                &format!("{osc}.bank"),
                "WT Bank",
                0.,
                banks::BANKS as f64,
                0.,
            ),
            enum_spec(&format!("{osc}.warpMode"), "Warp Mode", 0., 3., 0.),
            normalized(&format!("{osc}.warp"), "Warp Amount"),
        ]);
    }
    result.extend([
        normalized("fm", "B → A Phase Modulation"),
        normalized("ring", "Ring Modulation"),
        enum_spec("lfo2.shape", "LFO 2 Shape", 0., 3., 0.),
        spec(
            "lfo2.rateHz",
            "LFO 2 Rate",
            Unit::Hz,
            0.01,
            30.,
            0.5,
            Smooth::None,
            Map::Log,
        ),
        normalized("lfo2.phase", "LFO 2 Phase"),
        seconds("modEnv.attack", "Mod Attack", 0.005),
        seconds("modEnv.decay", "Mod Decay", 0.3),
        normalized("modEnv.sustain", "Mod Sustain"),
        seconds("modEnv.release", "Mod Release", 0.2),
    ]);
    for env in ["amp", "filterEnv", "modEnv"] {
        for stage in ["attack", "decay", "release"] {
            result.push(bipolar(
                &format!("{env}.{stage}Curve"),
                &format!("{stage} Curve"),
            ));
        }
    }
    for i in 1..=4 {
        result.push(normalized(&format!("macro{i}"), &format!("Macro {i}")));
    }
    let route = |i: usize| {
        [
            enum_spec(&format!("mod.{i}.source"), "Source", 0., 17., 0.),
            enum_spec(
                &format!("mod.{i}.target"),
                "Target",
                0.,
                (TARGETS - 1) as f64,
                0.,
            ),
            bipolar(&format!("mod.{i}.amount"), "Amount"),
            bipolar(&format!("mod.{i}.curve"), "Curve"),
        ]
    };
    result.extend((0..8).flat_map(route));
    result.extend([
        enum_spec("oscA.octave", "Osc A Octave", -4., 4., 0.),
        enum_spec("oscB.octave", "Osc B Octave", -4., 4., 0.),
        enum_spec("sub.wave", "Sub Wave", 0., 5., 0.),
        stepped_continuous("oscA.level", "Osc A Level", 0., 1., 1.),
        stepped_continuous("oscB.level", "Osc B Level", 0., 1., 1.),
    ]);
    result.extend((8..16).flat_map(route));
    result
}

#[derive(Clone, Copy, Default)]
pub struct Route {
    source: usize,
    target: usize,
    amount: f32,
    curve: f32,
}
#[derive(Clone, Copy)]
pub struct Advanced {
    pub banks: [usize; 3],
    pub warp_modes: [usize; 3],
    pub warps: [f32; 3],
    pub warp_mod_max: [f32; 3],
    pub warp2_mod_max: [f32; 3],
    pub fm: f32,
    pub fm_mod_max: f32,
    pub ring: f32,
    pub lfo2_shape: usize,
    pub lfo2_increment: f64,
    pub macros: [f32; 4],
    routes: [Route; 16],
    pub route_count: usize,
    pub enabled: bool,
    pub audio_routes: bool,
    /// Sources, as bits, that reach a pitch or filter target.
    pub control_sources: u32,
    pub fm_bandwidth: bool,
    pub uses_lfo1: bool,
    pub uses_lfo2: bool,
    pub levels: [f32; 3],
    pub uses_c: bool,
    pub uses_sub: bool,
    pub curves: [super::curves::Curve; 2],
    pub position_c: f32,
    pub wave_c: usize,
    pub morph_c: usize,
    pub filter2: filters::SecondFilter,
}
impl Advanced {
    pub fn new(v: &[f64], sample_rate: f64, bpm: f64) -> Self {
        let mut routes = [Route::default(); 16];
        let mut route_count = 0usize;
        for i in 0..16 {
            let p = if i < 8 {
                ROUTES + 4 * i
            } else {
                EXTRA_ROUTES + 4 * (i - 8)
            };
            let source = v[p] as usize;
            let amount = v[p + 2] as f32;
            if source != 0 && amount != 0. {
                routes[route_count] = Route {
                    source,
                    target: v[p + 1] as usize,
                    amount,
                    curve: v[p + 3] as f32,
                };
                route_count += 1;
            }
        }
        let uses_c = v[OSC_C + 13] != 0. || routes[..route_count].iter().any(|r| r.target == 15);
        let mut warp_mod_max = [0.0f32; 3];
        let mut warp2_mod_max = [0.0f32; 3];
        let mut fm_mod_max = 0.0f32;
        for r in &routes[..route_count] {
            let depth = r.amount.abs();
            match r.target {
                4 => warp_mod_max[0] += depth,
                5 => warp_mod_max[1] += depth,
                12 => warp_mod_max[2] += depth,
                24 => warp2_mod_max[0] += depth,
                25 => warp2_mod_max[1] += depth,
                26 => warp2_mod_max[2] += depth,
                6 => fm_mod_max += depth,
                _ => {}
            }
        }
        Self {
            banks: [
                v[BANK_A] as usize,
                v[BANK_B] as usize,
                v[OSC_C + 9] as usize,
            ],
            warp_modes: [
                v[WARP_MODE_A] as usize,
                v[WARP_MODE_B] as usize,
                v[OSC_C + 10] as usize,
            ],
            warps: [v[WARP_A] as f32, v[WARP_B] as f32, v[OSC_C + 11] as f32],
            warp_mod_max,
            warp2_mod_max,
            position_c: v[OSC_C + 6] as f32,
            wave_c: v[OSC_C] as usize,
            morph_c: v[OSC_C + 5] as usize,
            filter2: filters::SecondFilter::new(&v[FILTER2..]),
            curves: [LFO3, LFO4].map(|i| super::curves::Curve::new(&v[i..], bpm, sample_rate)),
            uses_c,
            uses_sub: v[params::SUB_LEVEL] != 0.
                || routes[..route_count].iter().any(|r| r.target == 17),
            fm: v[FM] as f32,
            fm_mod_max,
            ring: v[RING] as f32,
            lfo2_shape: v[LFO2] as usize,
            lfo2_increment: v[LFO2 + 1] / sample_rate,
            macros: std::array::from_fn(|i| v[MACROS + i] as f32),
            levels: [v[LEVEL_A] as f32, v[LEVEL_B] as f32, v[OSC_C + 13] as f32],
            enabled: route_count > 0
                || uses_c
                || v[FILTER2] != 0.
                || v[BANK_A] != 0.
                || v[BANK_B] != 0.
                || v[WARP_MODE_A] != 0.
                || v[WARP_MODE_B] != 0.
                || v[FM] != 0.
                || v[RING] != 0.,
            audio_routes: routes[..route_count]
                .iter()
                .any(|r| (2..=17).contains(&r.target) || r.target >= 24),
            control_sources: routes[..route_count]
                .iter()
                .filter(|r| r.target < 2 || (18..=23).contains(&r.target))
                .fold(0, |sources, r| sources | 1 << r.source),
            // A route can open within a control tick, even if it starts on zero.
            fm_bandwidth: v[FM] != 0. || routes[..route_count].iter().any(|r| r.target == 6),
            uses_lfo1: routes[..route_count].iter().any(|r| r.source == 1),
            uses_lfo2: routes[..route_count].iter().any(|r| r.source == 2),
            route_count,
            routes,
        }
    }
    #[inline]
    pub fn evaluate(&self, sources: &[f32; 18]) -> Modulation {
        let mut values = [0.; TARGETS];
        for route in &self.routes[..self.route_count] {
            let source = sources[route.source];
            let magnitude = source.abs();
            let shaped = source.signum() * (magnitude + route.curve * magnitude * (1. - magnitude));
            values[route.target] += shaped * route.amount;
        }
        values
    }
}
