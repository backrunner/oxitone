//! Control-thread dynamic loading and owned C ABI v2 instances.
mod instance;
mod validate;

use oxitone_core::wire::RegisteredPlugin;
#[cfg(not(target_family = "wasm"))]
use oxitone_core::wire::{AllowPlugins, RegisterPluginOptions};
#[cfg(not(target_family = "wasm"))]
pub type NativeLibrary = libloading::Library;
/// Wasm supports static entries only; a dynamic-library owner cannot be constructed.
#[cfg(target_family = "wasm")]
pub enum NativeLibrary {}
use oxitone_core::{codes, OxitoneError};
use oxitone_graph::abi_c::{OxiPluginEntryV2, OxiStateViewV2};
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, PluginResources};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{atomic::AtomicU64, Arc};

const MAX_MIGRATED_CONFIG_BYTES: usize = 1024 * 1024;

pub struct CPlugin {
    shared: Arc<LoadedPlugin>,
    pub registration: RegisteredPlugin,
}

pub(super) struct LoadedPlugin {
    descriptor: PluginDescriptor,
    entry: OxiPluginEntryV2,
    faults: AtomicU64,
    // Every instance retains this owner until after dispose has run.
    _library: Option<NativeLibrary>,
}

// SAFETY: ABI entry metadata is immutable, factories support independent
// instances on control threads, and each instance is used exclusively.
unsafe impl Send for LoadedPlugin {}
unsafe impl Sync for LoadedPlugin {}

pub(super) fn fault(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::REALTIME_FAULT, message)
}

pub fn library_hash(path: &Path) -> Result<String, OxitoneError> {
    let mut file =
        File::open(path).map_err(|e| OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string()))?;
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let n = file
            .read(&mut bytes)
            .map_err(|e| OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string()))?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

#[cfg(not(target_family = "wasm"))]
fn verify_signature(path: &Path) -> Result<(), OxitoneError> {
    #[cfg(target_os = "macos")]
    {
        let result = std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "-R", "anchor apple generic"])
            .arg(path)
            .output();
        if result.is_ok_and(|r| r.status.success()) {
            return Ok(());
        }
    }
    let _ = path;
    Err(OxitoneError::new(
        codes::PLUGIN_MANIFEST_MISMATCH,
        "signed-only requires a valid Apple-issued code signature",
    ))
}

/// Load explicitly trusted native code (ABI v2). All I/O and validation run here.
///
/// # Safety
/// The library and its dependencies must obey the C ABI v2, including valid
/// pointers, exclusive instance access, realtime-safe process/reset and no
/// unwinding across C calls. Loading arbitrary native code cannot be sandboxed.
#[cfg(not(target_family = "wasm"))]
pub unsafe fn load_plugin(
    options: &RegisterPluginOptions,
    policy: AllowPlugins,
) -> Result<Arc<CPlugin>, OxitoneError> {
    validate::manifest_version(&options.manifest)?;
    let path = std::fs::canonicalize(&options.library_path)
        .map_err(|e| OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string()))?;
    let sha256 = library_hash(&path)?;
    if let Some(expected) = &options.expected_hash {
        if expected.len() != 64 || !expected.eq_ignore_ascii_case(&sha256) {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "plugin SHA-256 mismatch",
            ));
        }
    }
    if policy == AllowPlugins::SignedOnly {
        verify_signature(&path)?;
    }
    let library = unsafe { NativeLibrary::new(&path) }
        .map_err(|e| OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string()))?;
    let entry = unsafe {
        let symbol = library
            .get::<unsafe extern "C" fn() -> *const OxiPluginEntryV2>(b"oxitone_plugin_entry_v2\0")
            .map_err(|e| OxitoneError::new(codes::PLUGIN_ABI_MISMATCH, e.to_string()))?;
        symbol()
    };
    unsafe { from_entry(entry, &options.manifest, sha256, Some(library)) }
}

/// Adapt a statically linked C ABI v2 entry with the same validation as dlopen.
///
/// # Safety
/// Entry and its function pointers must obey the ABI v2 and remain valid for
/// every resulting instance. `library` must retain any dynamically loaded code.
pub unsafe fn from_entry(
    entry: *const OxiPluginEntryV2,
    manifest: &oxitone_core::wire::PluginManifest,
    sha256: String,
    library: Option<NativeLibrary>,
) -> Result<Arc<CPlugin>, OxitoneError> {
    let (entry, descriptor) = unsafe { validate::entry(entry, manifest)? };
    Ok(Arc::new(CPlugin {
        registration: RegisteredPlugin {
            plugin_id: descriptor.plugin_id.clone(),
            plugin_version: descriptor.plugin_version.clone(),
            sha256,
        },
        shared: Arc::new(LoadedPlugin {
            descriptor,
            entry,
            faults: AtomicU64::new(0),
            _library: library,
        }),
    }))
}

impl CPlugin {
    pub fn fault_count(&self) -> u64 {
        self.shared
            .faults
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Control-thread validation of a structured/opaque JSON state payload.
    pub fn validate_config(&self, state: &serde_json::Value) -> Result<(), OxitoneError> {
        if !self.shared.descriptor.capabilities.supports_state {
            return Err(OxitoneError::new(
                "PluginConfigInvalid",
                "plugin does not support configuration state",
            ));
        }
        let bytes = serde_json::to_vec(state)
            .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?;
        let schema_cstr = self
            .shared
            .descriptor
            .state_schema
            .as_ref()
            .map(|s| CString::new(s.as_str()))
            .transpose()
            .map_err(|_| OxitoneError::new("PluginConfigInvalid", "state schema contains NUL"))?;
        instance::run_validate_config(&self.shared, &bytes, schema_cstr.as_ref())
    }

    /// Control-thread bounded configuration migration from an older plugin version.
    pub fn migrate_config(
        &self,
        from_version: &str,
        state: &serde_json::Value,
    ) -> Result<serde_json::Value, OxitoneError> {
        let Some(migrate_fn) = self.shared.entry.migrate_config else {
            return Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin does not expose migrate_config",
            ));
        };
        let from_c = CString::new(from_version)
            .map_err(|_| OxitoneError::new("PluginConfigInvalid", "from_version contains NUL"))?;
        let bytes = serde_json::to_vec(state)
            .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?;
        let schema_cstr = self
            .shared
            .descriptor
            .state_schema
            .as_ref()
            .map(|s| CString::new(s.as_str()))
            .transpose()
            .map_err(|_| OxitoneError::new("PluginConfigInvalid", "state schema contains NUL"))?;
        let view = OxiStateViewV2 {
            bytes: if bytes.is_empty() {
                std::ptr::null()
            } else {
                bytes.as_ptr()
            },
            len: bytes.len() as u64,
            schema: schema_cstr
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
        };
        let mut out_buf = vec![0u8; MAX_MIGRATED_CONFIG_BYTES];
        let mut out_len = 0u32;
        let status = unsafe {
            migrate_fn(
                from_c.as_ptr(),
                &view,
                out_buf.as_mut_ptr(),
                out_buf.len() as u32,
                &mut out_len,
            )
        };
        if status != 0 || out_len as usize > out_buf.len() {
            return Err(OxitoneError::new(
                "PluginConfigInvalid",
                "plugin config migration failed or exceeded buffer budget",
            ));
        }
        serde_json::from_slice(&out_buf[..out_len as usize]).map_err(|e| {
            OxitoneError::new(
                "PluginConfigInvalid",
                format!("migrated config is not valid JSON: {e}"),
            )
        })
    }
}

impl Plugin for CPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.shared.descriptor
    }
    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        self.try_create(host)
            .expect("use try_create to handle native plugin allocation failures")
    }
    fn try_create(&self, host: &HostContext) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        Ok(Box::new(instance::CInstance::new_configured(
            self.shared.clone(),
            host,
            None,
            &PluginResources::new(),
        )?))
    }
    fn try_create_configured(
        &self,
        host: &HostContext,
        _parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        Ok(Box::new(instance::CInstance::new_configured(
            self.shared.clone(),
            host,
            state,
            &PluginResources::new(),
        )?))
    }
    fn try_create_with_resources(
        &self,
        host: &HostContext,
        _parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
        resources: &PluginResources,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        Ok(Box::new(instance::CInstance::new_configured(
            self.shared.clone(),
            host,
            state,
            resources,
        )?))
    }
}
