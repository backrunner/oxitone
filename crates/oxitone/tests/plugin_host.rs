#![forbid(unsafe_code)]

mod common;

use std::sync::Arc;

use oxitone::{
    codes, ChannelLayout, HostContext, NoteEventKind, Plugin, PluginCapabilities, PluginDescriptor,
    PluginFormat, PluginInstance, PluginKind, ProcessContext, RenderOptions,
};
use oxitone_plugin::{
    declare_plugin_entry, ParamSpec, Plugin as AbiPlugin, PluginFault, PluginMeta, ProcessBlock,
};

struct EmbeddedBeep {
    amp: f32,
    gain: f32,
}

const BEEP_PARAMS: [ParamSpec; 1] = [ParamSpec::new(c"gain", c"Gain", 0.0, 2.0, 0.5)];

impl AbiPlugin for EmbeddedBeep {
    const META: PluginMeta = PluginMeta::instrument(c"acme.beep", c"1.0.0", ChannelLayout::Stereo)
        .max_polyphony(4)
        .params(&BEEP_PARAMS);

    fn create(_host: oxitone_plugin::HostContext<'_>) -> Option<Self> {
        Some(Self {
            amp: 0.0,
            gain: 0.5,
        })
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) -> Result<(), PluginFault> {
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        for p in block.parameters {
            if p.parameter_index == 0 {
                self.gain = p.value as f32;
            }
        }
        let mut note_idx = 0;
        for f in 0..block.frames {
            while note_idx < block.notes.len() && block.notes[note_idx].frame_offset == f as u32 {
                let n = block.notes[note_idx];
                self.amp = match n.kind {
                    NoteEventKind::NoteOn => n.velocity,
                    NoteEventKind::NoteOff => 0.0,
                };
                note_idx += 1;
            }
            let sample = self.amp * self.gain * 0.25;
            block.outputs[0][f] = sample;
            block.outputs[1][f] = sample;
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.amp = 0.0;
    }
}

declare_plugin_entry!(static BEEP_ENTRY: EmbeddedBeep);

struct NativePulse {
    descriptor: PluginDescriptor,
}

impl NativePulse {
    fn new(id: &str) -> Self {
        Self {
            descriptor: PluginDescriptor {
                plugin_id: id.into(),
                plugin_version: "1.0.0".into(),
                kind: PluginKind::Instrument,
                input_layout: ChannelLayout::None,
                output_layout: ChannelLayout::Stereo,
                parameters: vec![],
                capabilities: PluginCapabilities::default(),
                resources: Vec::new(),
                state_schema: None,
                max_polyphony: Some(2),
            },
        }
    }
}

impl Plugin for NativePulse {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }

    fn create(&self, _host: &HostContext) -> Box<dyn PluginInstance> {
        struct Inst(f32);
        impl PluginInstance for Inst {
            fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) {}
            fn process(&mut self, ctx: &mut ProcessContext<'_>) {
                if !ctx.note_events.is_empty() {
                    self.0 = 0.1;
                }
                for out in ctx.outputs.iter_mut() {
                    out[..ctx.frames].fill(self.0);
                }
            }
            fn reset(&mut self) {
                self.0 = 0.0;
            }
            fn tail_frames(&self) -> u64 {
                0
            }
            fn latency_frames(&self) -> u64 {
                0
            }
        }
        Box::new(Inst(0.0))
    }
}

#[test]
fn embedded_oxitone_plugin_and_native_trait_plugins_compile_and_render() {
    let mut engine = common::simulated_engine();
    let reg = engine.register_embedded_plugin::<EmbeddedBeep>().unwrap();
    assert_eq!(reg.plugin_id, "acme.beep");
    // Re-registering same embedded plugin is idempotent.
    assert_eq!(
        engine.register_embedded_plugin::<EmbeddedBeep>().unwrap(),
        reg
    );

    let info = engine.plugin_info("acme.beep", "1.0.0").unwrap();
    assert_eq!(info.format, PluginFormat::Oxi);
    assert_eq!(info.abi_major, Some(1));
    assert_eq!(info.kind, "instrument");

    let snap = common::playable_snapshot("acme.beep", "1.0.0");
    engine.compile(&snap).unwrap();

    let dir = common::temp_dir("plugin-host");
    let out = dir.join("beep.wav");
    let report = engine
        .render_wav(&snap, &RenderOptions::new(&out), None)
        .unwrap();
    assert!(report.files[0].peak_dbfs > -40.0);

    // Built-in ID reservation enforced for both embedded and native plugins.
    let err = engine
        .register_native_plugin(Arc::new(NativePulse::new("oxitone.wavetable")))
        .unwrap_err();
    assert_eq!(err.code, codes::PLUGIN_MANIFEST_MISMATCH);

    let native = Arc::new(NativePulse::new("acme.native"));
    engine.register_native_plugin(native.clone()).unwrap();
    engine.register_native_plugin(native).unwrap();
    let native_info = engine.plugin_info("acme.native", "1.0.0").unwrap();
    assert_eq!(native_info.format, PluginFormat::Builtin);

    // Cross-domain collisions between embedded/C and native plugins must fail closed.
    let collide = engine
        .register_native_plugin(Arc::new(NativePulse::new("acme.beep")))
        .unwrap_err();
    assert_eq!(collide.code, codes::PLUGIN_MANIFEST_MISMATCH);

    let diags = engine.plugin_diagnostics();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].faults, 0);

    let _ = std::fs::remove_dir_all(&dir);
}
