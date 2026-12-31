#![forbid(unsafe_code)]

use oxitone_plugin::{
    manifest_json_from_meta, ChannelLayout, HostContext, NoteEventKind, ParamMapping, ParamRate,
    ParamSpec, ParamUnit, Plugin, PluginFault, PluginMeta, ProcessBlock, Smoothing,
    StaticPluginEntry,
};

struct TestSynth {
    gain: f32,
    freq: f32,
    tail: u64,
}

const SYNTH_PARAMS: [ParamSpec; 2] = [
    ParamSpec::new(c"gain", c"Gain", 0.0, 1.0, 0.5)
        .unit(ParamUnit::Normalized)
        .smoothing(Smoothing::OnePole)
        .rate(ParamRate::Audio)
        .mapping(ParamMapping::Linear),
    ParamSpec::new(c"cutoff", c"Cutoff", 20.0, 20_000.0, 1_000.0)
        .unit(ParamUnit::Hz)
        .mapping(ParamMapping::Log)
        .automatable(false),
];

impl Plugin for TestSynth {
    const META: PluginMeta =
        PluginMeta::instrument(c"acme.test_synth", c"1.2.3", ChannelLayout::Stereo)
            .min_host_version(c"0.1.0")
            .max_host_version_exclusive(c"0.2.0")
            .max_polyphony(8)
            .reports_tail(true)
            .params(&SYNTH_PARAMS);

    fn create(_host: HostContext<'_>) -> Option<Self> {
        Some(Self {
            gain: 0.5,
            freq: 1_000.0,
            tail: 0,
        })
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) -> Result<(), PluginFault> {
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        let mut amp = 0.0f32;
        for note in block.notes {
            if note.kind == NoteEventKind::NoteOn {
                amp = note.velocity;
                self.tail = 64;
            }
        }
        for param in block.parameters {
            if param.parameter_index == 0 {
                self.gain = param.value as f32;
            } else if param.parameter_index == 1 {
                self.freq = param.value as f32;
            }
        }
        let val = amp * self.gain + (self.freq * 0.0);
        for out in block.outputs.iter_mut() {
            out[..block.frames].fill(val);
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.tail = 0;
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        16
    }
}

oxitone_plugin::export_plugin!(TestSynth);

struct TestSidechainFx {
    mix: f32,
}

const FX_PARAMS: [ParamSpec; 1] = [ParamSpec::new(c"mix", c"Mix", -1.0, 1.0, 0.0)
    .mapping(ParamMapping::Bipolar)
    .smoothing(Smoothing::Linear)];

impl Plugin for TestSidechainFx {
    const META: PluginMeta = PluginMeta::effect(
        c"acme.sc_fx",
        c"0.2.0",
        ChannelLayout::Stereo,
        ChannelLayout::Stereo,
    )
    .sidechain_input(true)
    .params(&FX_PARAMS);

    fn create(_host: HostContext<'_>) -> Option<Self> {
        Some(Self { mix: 0.0 })
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) -> Result<(), PluginFault> {
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        for param in block.parameters {
            if param.parameter_index == 0 {
                self.mix = param.value as f32;
            }
        }
        for ch in 0..2 {
            for i in 0..block.frames {
                let sc = block.sidechain.map_or(0.0, |s| s[ch][i]);
                block.outputs[ch][i] = block.inputs[ch][i] + sc * self.mix;
            }
        }
        Ok(())
    }
}

oxitone_plugin::declare_plugin_entry!(pub static FX_ENTRY: TestSidechainFx);

#[test]
fn safe_plugin_macros_and_manifest_generation() {
    let synth_entry = TestSynth::static_entry();
    assert!(!synth_entry.as_ptr().is_null());
    assert_eq!(synth_entry.as_raw().abi_major, 1);
    assert_eq!(oxitone_plugin_entry_v1(), synth_entry.as_ptr());

    let fx_entry = TestSidechainFx::static_entry();
    assert_eq!(fx_entry.as_ptr(), FX_ENTRY.as_ptr());

    let synth_json = manifest_json_from_meta(&TestSynth::META).expect("synth manifest JSON");
    assert!(synth_json.contains("\"pluginId\":\"acme.test_synth\""));
    assert!(synth_json.contains("\"smoothing\":\"one-pole\""));
    assert!(synth_json.contains("\"automation\":false"));
    assert!(synth_json.contains("\"maxPolyphony\":8"));
    assert!(synth_json.contains("\"maxHostVersionExclusive\":\"0.2.0\""));

    let fx_json = manifest_json_from_meta(&TestSidechainFx::META).expect("fx manifest JSON");
    assert!(fx_json.contains("\"kind\":\"effect\""));
    assert!(fx_json.contains("\"sidechainInput\":true"));
    assert!(!fx_json.contains("maxPolyphony"));
}
