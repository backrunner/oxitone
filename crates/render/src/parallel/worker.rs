//! Realtime DSP helper worker loop and P-core sizing for `RtPool`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
#[cfg(target_os = "macos")]
use std::time::Duration;

#[cfg(target_os = "macos")]
use oxitone_io_macos::AudioWorkgroup;

use super::native::{ErasedFn, Failure, PoolInner};

/// Brief spin before parking so consecutive phases within one audio block
/// (instruments -> chains -> mixer levels) dispatch in sub-microsecond time
/// without OS wakeups, while idle graphs sleep at ~0% CPU.
const IDLE_SPINS: u32 = 1024;

#[cfg(target_os = "macos")]
fn perf_core_count() -> usize {
    extern "C" {
        fn sysctlbyname(
            name: *const std::ffi::c_char,
            oldp: *mut std::ffi::c_void,
            oldlenp: *mut usize,
            newp: *mut std::ffi::c_void,
            newlen: usize,
        ) -> i32;
    }
    let mut count: u32 = 0;
    let mut size = std::mem::size_of::<u32>();
    let name = c"hw.perflevel0.physicalcpu";
    // SAFETY: `name` is NUL-terminated; `count` and `size` match `u32`.
    let status = unsafe {
        sysctlbyname(
            name.as_ptr(),
            (&mut count as *mut u32).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if status == 0 && count > 0 {
        return count as usize;
    }
    thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

#[cfg(not(target_os = "macos"))]
fn perf_core_count() -> usize {
    thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

pub(super) fn desired_helpers() -> usize {
    perf_core_count().saturating_sub(1).min(7)
}

pub(super) fn worker_loop(id: usize, inner: Arc<PoolInner>) {
    oxitone_dsp::ftz::set_ftz_daz(true);
    #[cfg(target_os = "macos")]
    {
        let period = Duration::from_micros(2_667);
        let _ = oxitone_io_macos::thread::set_time_constraint(period, period / 2, period);
    }
    let bit = 1u64 << id;
    let mut spins: u32 = 0;
    #[cfg(target_os = "macos")]
    let mut wg_gen = inner.workgroup_gen.load(Ordering::Acquire);
    #[cfg(target_os = "macos")]
    let mut active_wg: Option<AudioWorkgroup> =
        inner.workgroup.lock().ok().and_then(|guard| guard.clone());
    inner.ready_workers.fetch_add(1, Ordering::Release);

    loop {
        #[cfg(target_os = "macos")]
        let _wg_guard = active_wg.as_ref().and_then(|wg| wg.join());

        loop {
            if let Some(_participant) = inner.batch.try_join(bit) {
                spins = 0;
                let result = catch_unwind(AssertUnwindSafe(|| {
                    let count = inner.item_count.load(Ordering::Relaxed);
                    let raw_fn = inner.task_fn.load(Ordering::Relaxed);
                    let data = inner.task_data.load(Ordering::Relaxed) as *const ();
                    // SAFETY: the acquired participation bit keeps this
                    // batch's function and stack data live until we leave.
                    let func: ErasedFn = unsafe { std::mem::transmute(raw_fn) };
                    loop {
                        let idx = inner.next_item.0.fetch_add(1, Ordering::Relaxed);
                        if idx >= count || inner.has_error.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                        // SAFETY: each index is claimed once in this batch.
                        unsafe { func(data, idx) }?;
                    }
                }));
                let failure = match result {
                    Ok(Ok(())) => continue,
                    Ok(Err(err)) => Failure::Error(err),
                    Err(payload) => Failure::Panic(payload),
                };
                inner.has_error.store(true, Ordering::Relaxed);
                // At most one failure per helper per publication.
                let queued = inner.failures.push(failure);
                debug_assert!(queued.is_ok());
                continue;
            }

            if inner.shutdown.load(Ordering::Acquire) {
                return;
            }

            #[cfg(target_os = "macos")]
            {
                let latest_wg_gen = inner.workgroup_gen.load(Ordering::Acquire);
                if latest_wg_gen != wg_gen {
                    wg_gen = latest_wg_gen;
                    break;
                }
            }

            if spins < IDLE_SPINS {
                spins += 1;
                core::hint::spin_loop();
            } else {
                // Announce before rechecking. Publication and workgroup
                // changes do the reverse with SeqCst operations: either we
                // observe the change or the publisher sees the parked bit.
                // Shutdown unconditionally unparks every helper.
                inner.parked_mask.0.fetch_or(bit, Ordering::SeqCst);
                #[cfg(target_os = "macos")]
                let wg_unchanged = inner.workgroup_gen.load(Ordering::SeqCst) == wg_gen;
                #[cfg(not(target_os = "macos"))]
                let wg_unchanged = true;
                if !inner.batch.invited(bit)
                    && !inner.shutdown.load(Ordering::Acquire)
                    && wg_unchanged
                {
                    thread::park();
                }
                inner.parked_mask.0.fetch_and(!bit, Ordering::Relaxed);
                spins = 0;
            }
        }

        #[cfg(target_os = "macos")]
        {
            drop(_wg_guard);
            active_wg = inner.workgroup.lock().ok().and_then(|guard| guard.clone());
        }
    }
}
