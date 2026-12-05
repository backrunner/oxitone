//! Realtime DSP helper worker loop and P-core sizing for `RtPool`.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[cfg(target_os = "macos")]
use oxitone_io_macos::AudioWorkgroup;

use super::native::{ErasedFn, PoolInner};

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
    let mut last_epoch = 0u64;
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
            let current_epoch = inner.epoch.0.load(Ordering::Acquire);
            if current_epoch != last_epoch {
                last_epoch = current_epoch;
                spins = 0;
                if id < inner.worker_limit.load(Ordering::Relaxed) {
                    let count = inner.item_count.load(Ordering::Relaxed);
                    let raw_fn = inner.task_fn.load(Ordering::Relaxed);
                    let data = inner.task_data.load(Ordering::Relaxed) as *const ();
                    // SAFETY: caller published `task_fn`/`task_data` before
                    // bumping `epoch` and waits for `active_workers == 0`.
                    let func: ErasedFn = unsafe { std::mem::transmute(raw_fn) };
                    loop {
                        let idx = inner.next_item.0.fetch_add(1, Ordering::Relaxed);
                        if idx >= count {
                            break;
                        }
                        if !inner.has_error.load(Ordering::Relaxed) {
                            if let Err(err) = unsafe { func(data, idx) } {
                                inner.has_error.store(true, Ordering::Release);
                                if let Ok(mut slot) = inner.error.lock() {
                                    if slot.is_none() {
                                        *slot = Some(err);
                                    }
                                }
                            }
                        }
                    }
                    inner.active_workers.0.fetch_sub(1, Ordering::Release);
                }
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
                inner.parked_mask.0.fetch_or(bit, Ordering::SeqCst);
                #[cfg(target_os = "macos")]
                let wg_unchanged = inner.workgroup_gen.load(Ordering::SeqCst) == wg_gen;
                #[cfg(not(target_os = "macos"))]
                let wg_unchanged = true;
                if inner.epoch.0.load(Ordering::SeqCst) == last_epoch
                    && !inner.shutdown.load(Ordering::Acquire)
                    && wg_unchanged
                {
                    thread::park_timeout(Duration::from_millis(2));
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
