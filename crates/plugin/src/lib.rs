//! Safe Rust SDK for Oxitone Plugin ABI v1 instruments and effects.
//!
//! Implement [`Plugin`] on your DSP type and expose it either with
//! [`export_plugin!`] (for `.dylib` plugins and Wasm static entries) or
//! [`declare_plugin_entry!`] (for multiple embedded plugins inside one host).
//! Plugin crates using this SDK require zero `unsafe` code.

pub mod abi;
mod context;
mod descriptor;
mod manifest;
mod param;
mod static_entry;

pub use abi::{NoteEvent, NoteEventKind, OxiParameterEventV1};
pub use context::{HostContext, PluginFault, ProcessBlock};
pub use descriptor::{ChannelLayout, PluginKind, PluginMeta};
pub use manifest::manifest_json_from_meta;
pub use param::{ParamMapping, ParamRate, ParamSpec, ParamUnit, Smoothing};
pub use static_entry::{StaticDescriptor, StaticEntry, StaticParams};

/// Safe Plugin ABI v1 contract for Rust instruments and effects.
pub trait Plugin: Send + Sized + 'static {
    const META: PluginMeta;

    fn create(host: HostContext) -> Option<Self>;
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault>;
    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault>;

    fn reset(&mut self) {}
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}

/// Implemented automatically by [`declare_plugin_entry!`] and [`export_plugin!`].
pub trait StaticPluginEntry: Plugin {
    fn static_entry() -> &'static StaticEntry;
}

/// Build a validated static C descriptor from `P::META` and `params`.
pub const fn build_descriptor<P: Plugin, const N: usize>(
    params: &'static StaticParams<N>,
) -> StaticDescriptor {
    assert!(
        P::META.params_slice().len() == N,
        "parameter count mismatch"
    );
    StaticDescriptor(P::META.to_raw_descriptor(params.as_ptr()))
}

/// Build a C ABI v1 entry record wired to panic-guarded trampolines for `P`.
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
    })
}

/// Declare a named static C ABI v1 entry and implement [`StaticPluginEntry`].
#[macro_export]
macro_rules! declare_plugin_entry {
    ($vis:vis static $ident:ident : $ty:ty) => {
        $vis static $ident: $crate::StaticEntry = {
            static PARAMS: $crate::StaticParams<
                { <$ty as $crate::Plugin>::META.params_slice().len() },
            > = $crate::StaticParams::from_slice(<$ty as $crate::Plugin>::META.params_slice());
            static DESCRIPTOR: $crate::StaticDescriptor =
                $crate::build_descriptor::<$ty, { <$ty as $crate::Plugin>::META.params_slice().len() }>(
                    &PARAMS,
                );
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
    use std::ffi::c_void;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use crate::abi::{OxiHostContextV1, OxiProcessContextV1};
    use crate::context::with_process_block;
    use crate::{HostContext, Plugin};

    pub unsafe extern "C" fn create<P: Plugin>(host_ptr: *const OxiHostContextV1) -> *mut c_void {
        if host_ptr.is_null() || !host_ptr.is_aligned() {
            return std::ptr::null_mut();
        }
        // SAFETY: `host_ptr` is non-null and aligned for the duration of `create`.
        let raw = unsafe { &*host_ptr };
        let host = HostContext {
            sample_rate: raw.sample_rate,
            max_block_size: raw.max_block_size,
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
        // SAFETY: host transfers unique ownership created by `create::<P>`.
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
        // SAFETY: host guarantees exclusive access to a live `P` instance.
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
        // SAFETY: host guarantees exclusive access to a live `P` instance.
        catch_unwind(AssertUnwindSafe(|| {
            let plugin = unsafe { &mut *ptr.cast::<P>() };
            with_process_block(ctx, &P::META, |block| plugin.process(block))
        }))
        .unwrap_or(1)
    }

    pub unsafe extern "C" fn reset<P: Plugin>(ptr: *mut c_void) {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return;
        }
        // SAFETY: host guarantees exclusive access to a live `P` instance.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            unsafe { &mut *ptr.cast::<P>() }.reset()
        }));
    }

    pub unsafe extern "C" fn tail_frames<P: Plugin>(ptr: *const c_void) -> u64 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 0;
        }
        // SAFETY: host guarantees exclusive access to a live `P` instance.
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { &*ptr.cast::<P>() }.tail_frames()
        }))
        .unwrap_or(0)
    }

    pub unsafe extern "C" fn latency_frames<P: Plugin>(ptr: *const c_void) -> u64 {
        if ptr.is_null() || !ptr.cast::<P>().is_aligned() {
            return 0;
        }
        // SAFETY: host guarantees exclusive access to a live `P` instance.
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { &*ptr.cast::<P>() }.latency_frames()
        }))
        .unwrap_or(0)
    }
}
