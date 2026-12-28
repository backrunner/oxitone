//! 2x-oversampled analog warmth processor: triode/transformer/velvet circuits, body & silk.
use crate::effects::{
    controls::{Control as C, Controls},
    oversample::Oversampler2x,
};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const LATENCY: usize = crate::effects::oversample::LATENCY_2X;

const TABLE: [C; 7] = [
    C::db("driveDb", "Drive", 0., 24., 6.),
    C::choice("character", "Circuit", 2., 0.),
    C::db("bodyDb", "Body", -6., 9., 2.),
    C::hz("bodyHz", "Body Freq", 60., 600., 180.),
    C::bipolar("silk", "High Silk", -1., 1., -0.2),
    C::linear("amount", "Blend", 0., 1., 0.75),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct WarmthPlugin;
impl Plugin for WarmthPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.warmth",
            &TABLE,
            PluginCapabilities::default(),
        )
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate, h.max_block_size))
    }
    fn try_create_configured(
        &self,
        h: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(h.sample_rate, h.max_block_size);
        instance.controls.snap_map(parameters);
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<7>,
    body: [BiquadF64; 2],
    silk: [BiquadF64; 2],
    os: [Oversampler2x; 2],
    dry_delay: [[f32; LATENCY]; 2],
    delay_pos: usize,
    body_buf: [Vec<f32>; 2],
    delayed_dry: [Vec<f32>; 2],
    drive_buf: Vec<f64>,
    char_buf: Vec<u8>,
    silk_buf: Vec<f64>,
    amount_buf: Vec<f64>,
    out_buf: Vec<f64>,
    flux_low: [f64; 2],
    dc_state: [f64; 2],
    tick: u8,
    silk_tick: [u8; 2],
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let len = (block as usize).max(1);
        let bc = design(
            BiquadKind::LowShelf,
            rate,
            180.,
            std::f64::consts::FRAC_1_SQRT_2,
            2.,
        );
        let sc = design(
            BiquadKind::HighShelf,
            rate,
            6500.,
            std::f64::consts::FRAC_1_SQRT_2,
            -0.9,
        );
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            body: [BiquadF64::new(bc), BiquadF64::new(bc)],
            silk: [BiquadF64::new(sc), BiquadF64::new(sc)],
            os: std::array::from_fn(|_| Oversampler2x::new(len)),
            dry_delay: [[0.; LATENCY]; 2],
            delay_pos: 0,
            body_buf: [vec![0.; len], vec![0.; len]],
            delayed_dry: [vec![0.; len], vec![0.; len]],
            drive_buf: vec![1.; len],
            char_buf: vec![0; len],
            silk_buf: vec![-0.9; len],
            amount_buf: vec![0.75; len],
            out_buf: vec![1.; len],
            flux_low: [0.; 2],
            dc_state: [0.; 2],
            tick: 0,
            silk_tick: [0; 2],
        }
    }
}

#[inline]
fn shape(xd: f64, mode: u8, flux: f64) -> f64 {
    match mode {
        1 => {
            let t = xd.tanh();
            (xd + 0.22 * flux).tanh() + 0.12 * (super::centered_tanh(t, 0.3f64.tanh()) - t)
        }
        2 => 0.65 * xd.tanh() + 0.35 * (xd / (1. + xd.abs())),
        _ => super::centered_tanh(xd.tanh(), 0.35f64.tanh()) / 0.8866,
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, block: u32) {
        let len = (block as usize).max(1);
        self.rate = rate;
        self.controls.set_rate(rate);
        self.os = std::array::from_fn(|_| Oversampler2x::new(len));
        self.body_buf = [vec![0.; len], vec![0.; len]];
        self.delayed_dry = [vec![0.; len], vec![0.; len]];
        self.drive_buf = vec![1.; len];
        self.char_buf = vec![0; len];
        self.silk_buf = vec![-0.9; len];
        self.amount_buf = vec![0.75; len];
        self.out_buf = vec![1.; len];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let max_chunk = self.drive_buf.len().max(1);
        let rate2x = self.rate * 2.;
        let flux_c = 1. - (-std::f64::consts::TAU * 180. / rate2x).exp();
        let dc_c = 1. - (-std::f64::consts::TAU * 15. / self.rate).exp();
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            for n in 0..frames {
                let v = self.controls.next();
                if self.tick == 0 {
                    let bc = design(
                        BiquadKind::LowShelf,
                        self.rate,
                        v[3],
                        std::f64::consts::FRAC_1_SQRT_2,
                        v[2],
                    );
                    for ch in 0..2 {
                        self.body[ch].set_coeffs(bc);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                self.drive_buf[n] = 10f64.powf(v[0] / 20.);
                self.char_buf[n] = v[1].round().clamp(0., 2.) as u8;
                self.silk_buf[n] = v[4] * 4.5;
                self.amount_buf[n] = v[5];
                self.out_buf[n] = crate::effects::db_to_linear_f64(v[6]);
                for ch in 0..2 {
                    let raw = ctx.inputs[ch][offset + n];
                    let x = if raw.is_finite() { raw } else { 0.0 };
                    self.delayed_dry[ch][n] = self.dry_delay[ch][self.delay_pos];
                    self.dry_delay[ch][self.delay_pos] = x;
                    self.body_buf[ch][n] = self.body[ch].next(x);
                }
                self.delay_pos = (self.delay_pos + 1) % LATENCY;
            }
            let drive = &self.drive_buf[..frames];
            let chars = &self.char_buf[..frames];
            for ch in 0..2 {
                let flux = &mut self.flux_low[ch];
                let wet =
                    self.os[ch].process_roundtrip(&self.body_buf[ch][..frames], &mut |band| {
                        for (i, sample) in band.iter_mut().enumerate() {
                            let idx = i / 2;
                            let xd = *sample as f64 * drive[idx];
                            *flux += flux_c * (xd - *flux);
                            if flux.abs() < 1e-20 {
                                *flux = 0.;
                            }
                            *sample = shape(xd, chars[idx], *flux) as f32;
                        }
                    });
                for (n, &value) in wet.iter().enumerate() {
                    if self.silk_tick[ch] == 0 {
                        let sc = design(
                            BiquadKind::HighShelf,
                            self.rate,
                            6500.,
                            std::f64::consts::FRAC_1_SQRT_2,
                            self.silk_buf[n],
                        );
                        self.silk[ch].set_coeffs(sc);
                    }
                    self.silk_tick[ch] = (self.silk_tick[ch] + 1) & 31;
                    let v64 = f64::from(value);
                    self.dc_state[ch] =
                        flush_denormal_f64(self.dc_state[ch] + (v64 - self.dc_state[ch]) * dc_c);
                    let shaped = self.silk[ch].next((v64 - self.dc_state[ch]) as f32);
                    let amt = self.amount_buf[n];
                    let mix =
                        f64::from(self.delayed_dry[ch][n]) * (1. - amt) + f64::from(shaped) * amt;
                    ctx.outputs[ch][offset + n] = (mix * self.out_buf[n]) as f32;
                }
            }
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for b in self.body.iter_mut().chain(&mut self.silk) {
            b.reset();
        }
        for o in &mut self.os {
            o.reset();
        }
        self.dry_delay = [[0.; LATENCY]; 2];
        self.delay_pos = 0;
        self.flux_low = [0.; 2];
        self.dc_state = [0.; 2];
        self.tick = 0;
        self.silk_tick = [0; 2];
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        LATENCY as u64
    }
}
