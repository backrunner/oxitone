//! Four-band shelf / peak / peak / shelf EQ. Share one response per
//! stereo pair, redesigned on moving samples only, independent of host blocks.

use std::sync::OnceLock;

use super::state_variable::{Response, Stage};
use crate::effects::common::glide::Glide;
use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::biquad::BiquadKind;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::{descriptor, param};

const KINDS: [BiquadKind; 4] = [
    BiquadKind::LowShelf,
    BiquadKind::Peak,
    BiquadKind::Peak,
    BiquadKind::HighShelf,
];
const DEFAULT_FREQS: [f64; 4] = [120.0, 500.0, 2500.0, 8000.0];

pub struct EqPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for EqPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            let mut parameters = Vec::new();
            for band in 1..=4 {
                let prefix = format!("band{band}");
                parameters.push(param(
                    &format!("{prefix}.freqHz"),
                    &format!("Band {band} Frequency"),
                    ParameterUnit::Hz,
                    20.0,
                    20_000.0,
                    DEFAULT_FREQS[band - 1],
                    ParameterSmoothing::Linear,
                    ParameterMapping::Log,
                ));
                if band == 2 || band == 3 {
                    parameters.push(param(
                        &format!("{prefix}.q"),
                        &format!("Band {band} Q"),
                        ParameterUnit::Normalized,
                        0.1,
                        18.0,
                        1.0,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Log,
                    ));
                }
                parameters.push(param(
                    &format!("{prefix}.gainDb"),
                    &format!("Band {band} Gain"),
                    ParameterUnit::Db,
                    -24.0,
                    24.0,
                    0.0,
                    ParameterSmoothing::OnePole,
                    ParameterMapping::Linear,
                ));
            }
            descriptor("oxitone.eq", parameters, PluginCapabilities::default())
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(EqInstance::new(host.sample_rate, host.max_block_size))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = EqInstance::new(host.sample_rate, host.max_block_size);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        Ok(Box::new(instance))
    }
}

struct Band {
    freq: Glide,
    q: Glide,
    gain: Glide,
    stages: [Stage; 2],
    response: Response,
    flat: bool,
}

impl Band {
    fn new(rate: f64, hz: f64, q: f64, db: f64) -> Self {
        Self {
            freq: Glide::new(hz, rate, 10.),
            q: Glide::new(q, rate, 10.),
            gain: Glide::new(db, rate, 20.),
            stages: Default::default(),
            response: Response::default(),
            flat: true,
        }
    }

    fn redesign(&mut self, kind: BiquadKind, rate: f64) {
        let hz = self.freq.next();
        let q = self.q.next();
        let db = self.gain.next();
        self.flat = db == 0.;
        if self.flat {
            self.stages = Default::default();
        } else {
            self.response = Response::new(kind, rate, hz, q, db);
        }
    }

    #[inline]
    fn moving(&self) -> bool {
        self.freq.moving() || self.q.moving() || self.gain.moving()
    }
}

struct EqInstance {
    sample_rate: f64,
    bands: [Band; 4],
    first: bool,
}

impl EqInstance {
    fn new(sample_rate: f64, _max_block_size: u32) -> Self {
        Self {
            sample_rate,
            bands: DEFAULT_FREQS.map(|hz| Band::new(sample_rate, hz, 1., 0.)),
            first: true,
        }
    }

    /// Allocation-free `bandN.field` parsing (audio-thread safe).
    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let Some(rest) = id.strip_prefix("band") else {
            return;
        };
        let Some((index, field)) = rest.split_once('.') else {
            return;
        };
        let Ok(index) = index.parse::<usize>() else {
            return;
        };
        if !(1..=4).contains(&index) {
            return;
        }
        let band = &mut self.bands[index - 1];
        match field {
            "freqHz" => band.freq.set(value.clamp(20., 20000.)),
            "q" => band.q.set(value.clamp(0.1, 18.)),
            "gainDb" => band.gain.set(value.clamp(-24., 24.)),
            _ => {}
        }
    }
}

impl PluginInstance for EqInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, _: u32) {
        self.sample_rate = sample_rate;
        for band in &mut self.bands {
            *band = Band::new(
                sample_rate,
                band.freq.target(),
                band.q.target(),
                band.gain.target(),
            );
        }
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        if ctx.frames == 0 {
            return;
        }
        crate::effects::pass_inputs(ctx);
        let (left, right) = ctx.outputs.split_at_mut(1);
        for (band, kind) in self.bands.iter_mut().zip(KINDS) {
            if self.first {
                band.freq.reset();
                band.q.reset();
                band.gain.reset();
                band.redesign(kind, self.sample_rate);
            }
            if band.flat && !band.moving() {
                continue;
            }
            for n in 0..ctx.frames {
                if band.moving() {
                    band.redesign(kind, self.sample_rate);
                }
                if !band.flat {
                    left[0][n] = band.stages[0].next(left[0][n], &band.response);
                    right[0][n] = band.stages[1].next(right[0][n], &band.response);
                }
            }
        }
        self.first = false;
    }

    fn reset(&mut self) {
        for band in &mut self.bands {
            band.stages = Default::default();
        }
        self.first = true;
    }

    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
