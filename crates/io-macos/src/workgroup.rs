//! CoreAudio `os_workgroup_t` integration (macOS 11+). Joining the output
//! device's IO thread Audio Workgroup lets the kernel co-schedule the render
//! worker and parallel DSP threads on performance cores aligned to the HAL
//! callback deadline, lowering jitter and enabling tighter render-ahead
//! horizons.

#![cfg(target_os = "macos")]

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::NonNull;

use coreaudio_sys::AudioDeviceID;

use crate::props;

/// `kAudioDevicePropertyIOThreadOSWorkgroup` (`'oswg'`).
const K_AUDIO_DEVICE_PROPERTY_IO_THREAD_OS_WORKGROUP: u32 = u32::from_be_bytes(*b"oswg");

/// `os_workgroup_join_token_opaque_s` on 64-bit Darwin (`sig: u32` + 36 opaque bytes).
#[repr(C)]
#[derive(Clone, Copy)]
struct JoinToken {
    sig: u32,
    opaque: [u8; 36],
}

impl Default for JoinToken {
    fn default() -> Self {
        Self {
            sig: 0,
            opaque: [0; 36],
        }
    }
}

extern "C" {
    fn os_retain(object: *mut c_void) -> *mut c_void;
    fn os_release(object: *mut c_void);
    fn os_workgroup_join(wg: *mut c_void, token_out: *mut JoinToken) -> i32;
    fn os_workgroup_leave(wg: *mut c_void, token: *mut JoinToken);
}

/// Retained handle to a CoreAudio device's `os_workgroup_t`.
/// Thread-safe: Darwin `os_workgroup_t` objects are reference-counted and
/// designed to be joined concurrently from multiple realtime audio threads.
pub struct AudioWorkgroup {
    raw: NonNull<c_void>,
}

// SAFETY: `os_workgroup_t` is explicitly thread-safe for concurrent
// `os_retain`/`os_release`/`os_workgroup_join`/`os_workgroup_leave`.
unsafe impl Send for AudioWorkgroup {}
unsafe impl Sync for AudioWorkgroup {}

impl Clone for AudioWorkgroup {
    fn clone(&self) -> Self {
        // SAFETY: `self.raw` is a live `os_workgroup_t` retained by `self`.
        let retained = unsafe { os_retain(self.raw.as_ptr()) };
        Self {
            raw: NonNull::new(retained).unwrap_or(self.raw),
        }
    }
}

impl Drop for AudioWorkgroup {
    fn drop(&mut self) {
        // SAFETY: pairs with the owning reference from CoreAudio or `os_retain`.
        unsafe { os_release(self.raw.as_ptr()) };
    }
}

impl AudioWorkgroup {
    /// Query the output device's IO thread workgroup (`None` for aggregate or
    /// virtual devices that expose no workgroup). Control thread only.
    pub fn for_device(device: AudioDeviceID) -> Option<Self> {
        let raw: *mut c_void = props::get(
            device,
            &props::global(K_AUDIO_DEVICE_PROPERTY_IO_THREAD_OS_WORKGROUP),
        )
        .ok()?;
        NonNull::new(raw).map(|raw| Self { raw })
    }

    /// Join the current thread to this workgroup until the returned guard is
    /// dropped. Real-time safe (`os_workgroup_join` / `os_workgroup_leave`).
    pub fn join(&self) -> Option<WorkgroupJoinGuard<'_>> {
        let mut token = JoinToken::default();
        // SAFETY: `self.raw` is a live `os_workgroup_t` and `token` matches the
        // Darwin LP64 `os_workgroup_join_token_s` layout.
        let status = unsafe { os_workgroup_join(self.raw.as_ptr(), &mut token) };
        if status == 0 {
            Some(WorkgroupJoinGuard {
                workgroup: self,
                token,
                _not_send: PhantomData,
            })
        } else {
            None
        }
    }
}

/// RAII membership guard; must be dropped on the same thread that joined.
pub struct WorkgroupJoinGuard<'a> {
    workgroup: &'a AudioWorkgroup,
    token: JoinToken,
    /// Prevent sending the guard to another thread (`os_workgroup_leave` must
    /// run on the joining thread).
    _not_send: PhantomData<*mut ()>,
}

impl Drop for WorkgroupJoinGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: `token` was populated by a successful `os_workgroup_join` on
        // this thread and `self.workgroup` outlives this guard.
        unsafe { os_workgroup_leave(self.workgroup.raw.as_ptr(), &mut self.token) };
    }
}
