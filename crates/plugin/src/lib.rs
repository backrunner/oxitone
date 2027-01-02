//! Safe Rust SDK for Oxitone Plugin ABI 1.0 (OXP 1.0) instruments and effects.
//!
//! Implement [`Plugin`] on your DSP type and expose it either with
//! [`export_plugin!`] (for standalone `.oxp` cdylibs and Wasm entries) or
//! [`declare_plugin_entry!`] (for static embedded entries inside one host).
//! Plugin crates using this SDK require zero `unsafe` code.

pub mod abi;
mod context;
mod context_parse;
mod descriptor;
mod manifest;
mod param;
mod process_block;
mod static_entry;
mod transport;

pub use abi::{
    NoteEvent, NoteEventKind, OxiInitialParamV1, OxiParameterEventV1, ResampleTier, ResetReason,
    ResourceKind,
};
pub use context::{HostContext, PluginFault, ResourceView, ValidateContext};
pub use descriptor::{ChannelLayout, PluginKind, PluginMeta, ResourceSlotSpec};
pub use manifest::manifest_json_from_meta;
pub use param::{ParamMapping, ParamRate, ParamSpec, ParamUnit, Smoothing};
pub use process_block::ProcessBlock;
pub use static_entry::{StaticDescriptor, StaticEntry, StaticParams, StaticResources};
pub use transport::TransportInfo;

/// Safe Plugin ABI 1.0 contract for Rust instruments and effects.
pub trait Plugin: Send + Sized + 'static {
    const META: PluginMeta;

    fn create(host: HostContext<'_>) -> Option<Self>;
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault>;
    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault>;

    fn reset(&mut self) {}
    fn reset_with_reason(&mut self, _reason: ResetReason) {
        self.reset();
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
    fn sync_lookahead_frames(&self) -> u64 {
        0
    }
    fn validate_config(_ctx: ValidateContext<'_>) -> Result<(), &'static str> {
        Ok(())
    }
    fn migrate_config(_from_version: &str, _state: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

/// Implemented automatically by [`declare_plugin_entry!`] and [`export_plugin!`].
pub trait StaticPluginEntry: Plugin {
    fn static_entry() -> &'static StaticEntry;
}

/// Build a validated static C descriptor from `P::META`, `params`, and `resources`.
pub const fn build_descriptor<P: Plugin, const N: usize, const M: usize>(
    params: &'static StaticParams<N>,
    resources: &'static StaticResources<M>,
) -> StaticDescriptor {
    assert!(
        P::META.params_slice().len() == N,
        "parameter count mismatch"
    );
    assert!(
        P::META.resources_slice().len() == M,
        "resource slot count mismatch"
    );
    StaticDescriptor(P::META.to_raw_descriptor(params.as_ptr(), resources.as_ptr()))
}

/// Build a C ABI 1.0 entry record wired to panic-guarded trampolines for `P`.
pub const fn build_entry<P: Plugin>(descriptor: &'static StaticDescriptor) -> StaticEntry {
    StaticEntry(abi::OxiPluginEntryV1 {
        abi_major: abi::ABI_MAJOR,
        abi_minor: abi::ABI_MINOR,
        struct_size: std::mem::size_of::<abi::OxiPluginEntryV1>() as u32,
        descriptor: &descriptor.0,
        min_host_version: P::META.min_host_version_cstr().as_ptr(),
        create: Some(trampoline::create::<P>),
        dispose: Some(trampoline::dispose::<P>),
        prepare: Some(trampoline::prepare::<P>),
        process: Some(trampoline::process::<P>),
        reset: Some(trampoline::reset::<P>),
        tail_frames: Some(trampoline::tail_frames::<P>),
        latency_frames: Some(trampoline::latency_frames::<P>),
        validate_config: Some(trampoline::validate_config::<P>),
        migrate_config: if P::META.has_config_migrate() {
            Some(trampoline::migrate_config::<P>)
        } else {
            None
        },
        sync_lookahead_frames: if P::META.has_transport_aware() {
            Some(trampoline::sync_lookahead_frames::<P>)
        } else {
            None
        },
    })
}

/// Declare a named static C ABI 1.0 entry and implement [`StaticPluginEntry`].
#[macro_export]
macro_rules! declare_plugin_entry {
    ($vis:vis static $ident:ident : $ty:ty) => {
        $vis static $ident: $crate::StaticEntry = {
            static PARAMS: $crate::StaticParams<
                { <$ty as $crate::Plugin>::META.params_slice().len() },
            > = $crate::StaticParams::from_slice(<$ty as $crate::Plugin>::META.params_slice());
            static RESOURCES: $crate::StaticResources<
                { <$ty as $crate::Plugin>::META.resources_slice().len() },
            > = $crate::StaticResources::from_slice(<$ty as $crate::Plugin>::META.resources_slice());
            static DESCRIPTOR: $crate::StaticDescriptor = $crate::build_descriptor::<
                $ty,
                { <$ty as $crate::Plugin>::META.params_slice().len() },
                { <$ty as $crate::Plugin>::META.resources_slice().len() },
            >(&PARAMS, &RESOURCES);
            $crate::build_entry::<$ty>(&DESCRIPTOR)
        };

        impl $crate::StaticPluginEntry for $ty {
            fn static_entry() -> &'static $crate::StaticEntry {
                &$ident
            }
        }
    };
}

/// Export `oxitone_plugin_entry_v1` and implement [`StaticPluginEntry`] for `$ty`.
#[macro_export]
macro_rules! export_plugin {
    ($ty:ty) => {
        $crate::declare_plugin_entry!(static __OXITONE_EXPORTED_ENTRY: $ty);

        #[no_mangle]
        pub extern "C" fn oxitone_plugin_entry_v1() -> *const $crate::abi::OxiPluginEntryV1 {
            __OXITONE_EXPORTED_ENTRY.as_ptr()
        }
    };
}

#[doc(hidden)]
pub mod trampoline {
    use std::ffi::{c_char, c_void, CStr};
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::slice;

    use crate::abi::{
        OxiHostContextV1, OxiProcessContextV1, OxiStateViewV1, OxiValidateContextV1, ResetReason,
        OXI_RESET_LOOP, OXI_RESET_SEEK,
    };
    use crate::context_parse::{parse_host_context, parse_validate_context};
    use crate::process_block::with_process_block;
    use crate::Plugin;

    pub unsafe extern "C" fn create<P: Plugin>(host_ptr: *const OxiHostContextV1) -> *mut c_void {
        let Some(host) = (unsafe { parse_host_context(host_ptr) }) else {
            return std::ptr::null_mut();
        };
        match catch_unwind(AssertUnwindSafe(|| P::create(host))) {
            Ok(Some(plugin)) => Box::into_raw(Box::new(plugin)).cast(),
            Ok(None) | Err(_) => std::ptr::null_mut(),
        }
    }

    pub unsafe extern "C" fn dispose<P: Plugin>(ptr: *mut c_void) {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(unsafe { Box::from_raw(ptr.cast::<P>()) })
        }));
    }

    pub unsafe extern "C" fn prepare<P: Plugin>(
        ptr: *mut c_void,
        sample_rate: f64,
        max_block_size: u32,
    ) -> u32 {
        if ptr.is_null()
            || !ptr.cast::<P>().is_aligned()
            || !sample_rate.is_finite()
            || !(1.0..=768_000.0).contains(&sample_rate)
            || max_block_size == 0
            || max_block_size > 65_536
        {
            return 1;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            unsafe { &mut *ptr.cast::<P>() }.prepare(sample_rate, max_block_size)
        })) {
            Ok(Ok(())) => 0,
            Ok(Err(_)) | Err(_) => 1,
        }
    }

    pub unsafe extern "C" fn process<P: Plugin>(
        ptr: *mut c_void,
        ctx: *const OxiProcessContextV1,
    ) -> u32 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 1;
        }
        catch_unwind(AssertUnwindSafe(|| {
            let plugin = unsafe { &mut *ptr.cast::<P>() };
            with_process_block(ctx, &P::META, |block| plugin.process(block))
        }))
        .unwrap_or(1)
    }

    pub unsafe extern "C" fn reset<P: Plugin>(ptr: *mut c_void, reason: u32) {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return;
        }
        let reason = match reason {
            OXI_RESET_SEEK => ResetReason::Seek,
            OXI_RESET_LOOP => ResetReason::Loop,
            _ => ResetReason::Flush,
        };
        let _ = catch_unwind(AssertUnwindSafe(|| {
            unsafe { &mut *ptr.cast::<P>() }.reset_with_reason(reason)
        }));
    }

    pub unsafe extern "C" fn tail_frames<P: Plugin>(ptr: *const c_void) -> u64 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 0;
        }
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { &*ptr.cast::<P>() }.tail_frames()
        }))
        .unwrap_or(0)
    }

    pub unsafe extern "C" fn latency_frames<P: Plugin>(ptr: *const c_void) -> u64 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 0;
        }
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { &*ptr.cast::<P>() }.latency_frames()
        }))
        .unwrap_or(0)
    }

    pub unsafe extern "C" fn sync_lookahead_frames<P: Plugin>(ptr: *const c_void) -> u64 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 0;
        }
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { &*ptr.cast::<P>() }.sync_lookahead_frames()
        }))
        .unwrap_or(0)
    }

    pub unsafe extern "C" fn validate_config<P: Plugin>(
        ctx_ptr: *const OxiValidateContextV1,
        err_buf: *mut c_char,
        err_cap: u32,
    ) -> u32 {
        let Some(ctx) = (unsafe { parse_validate_context(ctx_ptr) }) else {
            return 1;
        };
        match catch_unwind(AssertUnwindSafe(|| P::validate_config(ctx))) {
            Ok(Ok(())) => 0,
            Ok(Err(msg)) => {
                if !err_buf.is_null() && err_cap > 0 {
                    let cap = (err_cap as usize) - 1;
                    let mut n = msg.len().min(cap);
                    while n > 0 && !msg.is_char_boundary(n) {
                        n -= 1;
                    }
                    let src = msg.as_bytes();
                    unsafe {
                        std::ptr::copy_nonoverlapping(src.as_ptr(), err_buf.cast::<u8>(), n);
                        *err_buf.add(n) = 0;
                    }
                }
                1
            }
            Err(_) => 1,
        }
    }

    pub unsafe extern "C" fn migrate_config<P: Plugin>(
        from_version: *const c_char,
        state_ptr: *const OxiStateViewV1,
        out_buf: *mut u8,
        out_cap: u32,
        out_len: *mut u32,
    ) -> u32 {
        if from_version.is_null()
            || state_ptr.is_null()
            || !state_ptr.is_aligned()
            || out_len.is_null()
            || !out_len.is_aligned()
        {
            return 1;
        }
        let Ok(from) = unsafe { CStr::from_ptr(from_version) }.to_str() else {
            return 1;
        };
        let raw = unsafe { &*state_ptr };
        let bytes = if raw.len == 0 {
            &[]
        } else if raw.bytes.is_null() || raw.len > 16 * 1024 * 1024 {
            return 1;
        } else {
            unsafe { slice::from_raw_parts(raw.bytes, raw.len as usize) }
        };
        match catch_unwind(AssertUnwindSafe(|| P::migrate_config(from, bytes))) {
            Ok(Some(migrated)) if migrated.len() <= out_cap as usize => {
                if !migrated.is_empty() {
                    if out_buf.is_null() {
                        return 1;
                    }
                    unsafe {
                        std::ptr::copy_nonoverlapping(migrated.as_ptr(), out_buf, migrated.len())
                    };
                }
                unsafe { *out_len = migrated.len() as u32 };
                0
            }
            _ => 1,
        }
    }
}
