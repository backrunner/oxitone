//! Clean-room parser for FL Studio `Fruity Wrapper` (`EV_PLUGIN_PARAMS` 213) TLV state chunks.
//!
//! Extracts wrapped third-party plugin identity (VST3 / VST2 / CLAP), canonical 32-hex Steinberg
//! VST3 Class ID (converting COM GUID byte order to canonical FUID display order), and raw VST3
//! `IComponent` / `IEditController` state streams for passthrough into `oxitone-vst3-host`.

use crate::ir::{ImportedExternalPlugin, ImportedExternalPluginFormat};

const CHUNK_PLUGIN_TYPE: u32 = 50;
const CHUNK_VST3_GUID: u32 = 52;
const CHUNK_PLUGIN_STATE: u32 = 53;
const CHUNK_PLUGIN_NAME: u32 = 54;
const CHUNK_PLUGIN_PATH: u32 = 55;
const CHUNK_PLUGIN_VENDOR: u32 = 56;

const STATE_SUB_COMPONENT: u32 = 3;
const STATE_SUB_CONTROLLER: u32 = 4;

/// `vst3-host` versioned state snapshot header (`vendor/vst3-host/src/plugin.rs`), capped at
/// `@oxitone/protocol`'s `VST3_MAX_STATE_BYTES` (4 MiB) so generated `Vst3Configuration` passes schema checks.
const VST3_HOST_STATE_MAGIC: &[u8; 16] = b"VST3HOST_STATE\0\0";
const VST3_HOST_STATE_VERSION: u32 = 1;
const VST3_HOST_NO_CONTROLLER: u32 = u32::MAX;
pub const MAX_VST3_HOST_STATE_BYTES: usize = 4 * 1024 * 1024;
const MAX_WRAPPER_STATE_BYTES: usize = 16 * 1024 * 1024;

/// Parse a `Fruity Wrapper` binary payload (`EV_PLUGIN_PARAMS`) into [`ImportedExternalPlugin`].
pub fn parse_fruity_wrapper(bytes: &[u8]) -> Option<ImportedExternalPlugin> {
    if bytes.len() < 16 {
        return None;
    }
    let mut pos = 4usize; // Skip 4-byte wrapper header version.
    let mut format = ImportedExternalPluginFormat::Unknown;
    let mut name: Option<String> = None;
    let mut vendor: Option<String> = None;
    let mut source_path: Option<String> = None;
    let mut vst3_class_id: Option<String> = None;
    let mut vst3_component_state: Option<Vec<u8>> = None;
    let mut vst3_controller_state: Option<Vec<u8>> = None;
    let mut saw_any_chunk = false;

    while pos.checked_add(12).is_some_and(|end| end <= bytes.len()) {
        let chunk_id =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
        let chunk_len = u64::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
            bytes[pos + 8],
            bytes[pos + 9],
            bytes[pos + 10],
            bytes[pos + 11],
        ]);
        pos += 12;
        let Ok(len) = usize::try_from(chunk_len) else {
            break;
        };
        let Some(end) = pos.checked_add(len) else {
            break;
        };
        if end > bytes.len() {
            break;
        }
        let payload = &bytes[pos..end];
        pos = end;
        saw_any_chunk = true;

        match chunk_id {
            CHUNK_PLUGIN_TYPE if payload.len() >= 4 => {
                let kind = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                format = match kind {
                    4 | 5 => ImportedExternalPluginFormat::Vst2,
                    7 | 8 => ImportedExternalPluginFormat::Vst3,
                    9 | 10 => ImportedExternalPluginFormat::Clap,
                    _ => ImportedExternalPluginFormat::Unknown,
                };
            }
            CHUNK_VST3_GUID if payload.len() == 16 => {
                let mut raw = [0u8; 16];
                raw.copy_from_slice(payload);
                vst3_class_id = Some(com_guid_to_canonical_vst3_hex(&raw));
            }
            CHUNK_PLUGIN_NAME => {
                let s = decode_wrapper_text(payload);
                if !s.is_empty() {
                    name = Some(s);
                }
            }
            CHUNK_PLUGIN_PATH => {
                let s = decode_wrapper_text(payload);
                if !s.is_empty() {
                    source_path = Some(s);
                }
            }
            CHUNK_PLUGIN_VENDOR => {
                let s = decode_wrapper_text(payload);
                if !s.is_empty() {
                    vendor = Some(s);
                }
            }
            CHUNK_PLUGIN_STATE if payload.len() <= MAX_WRAPPER_STATE_BYTES => {
                let (comp, ctrl) = parse_vst3_state_subchunks(payload);
                if comp.is_some() {
                    vst3_component_state = comp;
                    vst3_controller_state = ctrl;
                }
            }
            _ => {}
        }
    }

    if !saw_any_chunk {
        return None;
    }
    if format == ImportedExternalPluginFormat::Unknown {
        if let Some(p) = &source_path {
            let lower = p.to_ascii_lowercase();
            if lower.ends_with(".vst3") {
                format = ImportedExternalPluginFormat::Vst3;
            } else if lower.ends_with(".clap") {
                format = ImportedExternalPluginFormat::Clap;
            } else if lower.ends_with(".dll") || lower.ends_with(".vst") {
                format = ImportedExternalPluginFormat::Vst2;
            }
        }
    }

    Some(ImportedExternalPlugin {
        format,
        name,
        vendor,
        source_path,
        vst3_class_id,
        vst3_component_state,
        vst3_controller_state,
    })
}

/// Convert a 16-byte COM-ordered GUID from `Fruity Wrapper` chunk 52 into Steinberg's canonical
/// platform-independent 32-hex FUID string (swapping fields 0..4, 4..6, 6..8 to big-endian order).
pub fn com_guid_to_canonical_vst3_hex(raw: &[u8; 16]) -> String {
    let ordered = [
        raw[3], raw[2], raw[1], raw[0], raw[5], raw[4], raw[7], raw[6], raw[8], raw[9], raw[10],
        raw[11], raw[12], raw[13], raw[14], raw[15],
    ];
    let mut out = String::with_capacity(32);
    for b in ordered {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02X}");
    }
    out
}

/// Encode extracted VST3 component + optional controller streams into the exact binary envelope
/// accepted by `oxitone-vst3-host` (`VST3HOST_STATE\0\0`).
pub fn encode_vst3_host_state(component: &[u8], controller: Option<&[u8]>) -> Option<Vec<u8>> {
    let comp_len = u32::try_from(component.len()).ok()?;
    let ctrl_len = match controller {
        Some(c) => u32::try_from(c.len()).ok()?,
        None => VST3_HOST_NO_CONTROLLER,
    };
    let total = 28usize
        .checked_add(component.len())?
        .checked_add(controller.map_or(0, <[u8]>::len))?;
    if total > MAX_VST3_HOST_STATE_BYTES {
        return None;
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(VST3_HOST_STATE_MAGIC);
    out.extend_from_slice(&VST3_HOST_STATE_VERSION.to_le_bytes());
    out.extend_from_slice(&comp_len.to_le_bytes());
    out.extend_from_slice(&ctrl_len.to_le_bytes());
    out.extend_from_slice(component);
    if let Some(c) = controller {
        out.extend_from_slice(c);
    }
    Some(out)
}

fn parse_vst3_state_subchunks(blob: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    if blob.len() < 16 {
        return (None, None);
    }
    let mut pos = 4usize; // Skip 4-byte state sub-version.
    let mut component: Option<Vec<u8>> = None;
    let mut controller: Option<Vec<u8>> = None;
    while pos.checked_add(12).is_some_and(|end| end <= blob.len()) {
        let sid = u32::from_le_bytes([blob[pos], blob[pos + 1], blob[pos + 2], blob[pos + 3]]);
        let ssz = u64::from_le_bytes([
            blob[pos + 4],
            blob[pos + 5],
            blob[pos + 6],
            blob[pos + 7],
            blob[pos + 8],
            blob[pos + 9],
            blob[pos + 10],
            blob[pos + 11],
        ]);
        pos += 12;
        let Ok(len) = usize::try_from(ssz) else {
            break;
        };
        let Some(end) = pos.checked_add(len) else {
            break;
        };
        if end > blob.len() {
            break;
        }
        match sid {
            STATE_SUB_COMPONENT if len > 0 => component = Some(blob[pos..end].to_vec()),
            STATE_SUB_CONTROLLER if len > 0 => controller = Some(blob[pos..end].to_vec()),
            _ => {}
        }
        pos = end;
    }
    (component, controller)
}

fn decode_wrapper_text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}
