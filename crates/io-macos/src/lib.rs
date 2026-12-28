//! oxitone-io-macos — CoreAudio HAL output adapter
//! (03-audio-runtime-spec.md §低延迟和设备). Uses the
//! `AudioDeviceCreateIOProcID` HAL path directly (not AudioUnit HALOutput):
//! the IOProc receives the device's `AudioBufferList` with no AudioUnit
//! graph in between, the pull model lets the callback be a pure
//! ring→output copy, and listener registration is the same AudioObject
//! API either way. AudioQueue/AVAudioEngine are not used; there is no
//! input stream and no input permission request (input scope is never
//! touched — every property address here uses the output/global scope).
//!
//! The HAL callback reads an atomic validity flag, runs the supplied
//! realtime pull (buffered or direct) and copies into the output layout.
//! Property notifications on HAL control threads invalidate stale callbacks
//! and forward device events to the session monitor for rebuilds.

#[cfg(target_os = "macos")]
mod callback;
#[cfg(target_os = "macos")]
mod cf;
#[cfg(target_os = "macos")]
mod device;
#[cfg(target_os = "macos")]
mod events;
#[cfg(target_os = "macos")]
mod format;
#[cfg(target_os = "macos")]
mod props;
#[cfg(target_os = "macos")]
mod stream;
#[cfg(target_os = "macos")]
pub mod thread;
#[cfg(target_os = "macos")]
mod workgroup;

#[cfg(target_os = "macos")]
pub use device::{
    available_nominal_sample_rates, default_output_device, device_for_uid, device_is_alive,
    list_output_devices, OutputDeviceInfo,
};
#[cfg(target_os = "macos")]
pub use events::DeviceEvent;
#[cfg(target_os = "macos")]
pub use stream::{OutputStream, PreparedStream, Pull, StreamInfo, StreamRequest};
#[cfg(target_os = "macos")]
pub use workgroup::{AudioWorkgroup, WorkgroupJoinGuard};

#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(not(target_os = "macos"))]
pub use stub::*;
