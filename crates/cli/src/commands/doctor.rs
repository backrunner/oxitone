//! Native Rust `oxitone doctor` command.

use oxitone::{list_output_devices, Engine, PROTOCOL_VERSION};
use oxitone_core::{codes, OxitoneError};
use serde_json::json;

pub fn run() -> Result<(), OxitoneError> {
    let _engine = Engine::new(None)?;
    let devices = list_output_devices()?;
    let wire_devices: Vec<serde_json::Value> = devices
        .iter()
        .map(|device| {
            json!({
                "id": device.id,
                "name": device.name,
                "nominalSampleRates": device.nominal_sample_rates,
                "bufferFrameSizeRange": [
                    device.buffer_frame_size_range.0,
                    device.buffer_frame_size_range.1,
                ],
                "isDefault": device.is_default,
            })
        })
        .collect();
    let output = json!({
        "protocolVersion": PROTOCOL_VERSION,
        "devices": wire_devices,
    });
    let text = serde_json::to_string_pretty(&output).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize doctor output: {err}"),
        )
    })?;
    println!("{text}");
    Ok(())
}
