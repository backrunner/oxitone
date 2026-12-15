//! Master protection limiter instantiation helper for `RenderGraph::compile`.

use std::collections::BTreeMap;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ResampleQuality;
use oxitone_graph::abi::{HostContext, ParameterEvent, PluginInstance};
use oxitone_graph::PluginRegistry;

use super::{MASTER_LIMITER_PLUGIN_ID, MASTER_LIMITER_VERSION};

pub(super) fn build_master_limiter(
    enabled: bool,
    registry: &PluginRegistry,
    host: &HostContext,
    max_block: u32,
    resample_quality: Option<ResampleQuality>,
) -> Result<(Option<Box<dyn PluginInstance>>, u64), OxitoneError> {
    if !enabled {
        return Ok((None, 0));
    }
    let plugin = registry
        .lookup(MASTER_LIMITER_PLUGIN_ID, MASTER_LIMITER_VERSION)
        .ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "master limiter plugin is not registered",
                "$.engineOptions",
            )
        })?;
    let limiter_params = BTreeMap::from([("ceilingDb".to_string(), 0.0)]);
    let empty_res = oxitone_graph::PluginResources::new();
    let create_ctx = oxitone_graph::CreateContext {
        host,
        resample_quality: resample_quality.unwrap_or(ResampleQuality::Sinc256),
        parameters: &limiter_params,
        state: None,
        resources: &empty_res,
        callbacks: None,
    };
    let mut instance = plugin.try_create_v3(&create_ctx)?;
    instance.try_prepare(host.sample_rate, max_block)?;
    if !instance.initial_parameters_applied() {
        let params = [ParameterEvent {
            frame_offset: 0,
            parameter_id: "ceilingDb",
            value: 0.0,
        }];
        let in_l = [0.0f32; 1];
        let in_r = [0.0f32; 1];
        let mut out_l = [0.0f32; 1];
        let mut out_r = [0.0f32; 1];
        let inputs: [&[f32]; 2] = [&in_l, &in_r];
        let mut outputs: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
        let mut ctx = oxitone_graph::ProcessContext {
            frames: 1,
            sample_rate: host.sample_rate,
            inputs: &inputs,
            outputs: &mut outputs,
            note_events: &[],
            parameter_events: &params,
            sidechain: None,
            transport: None,
        };
        instance.process(&mut ctx);
        instance.reset();
    }
    let latency = instance.latency_frames();
    Ok((Some(instance), latency))
}
