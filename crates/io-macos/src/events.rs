//! Device-change notifications invalidate stale PCM and wake the monitor.
//! Notifications for these settings run off the audio thread. IOProc only
//! reads its own atomic flag and never consults the listener registry.

use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::Sender,
    Arc, Mutex, MutexGuard,
};

use coreaudio_sys::{
    kAudioDevicePropertyBufferFrameSize, kAudioDevicePropertyDeviceIsAlive,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertyPreferredChannelsForStereo,
    kAudioDevicePropertyStreams, kAudioDevicePropertyUsesVariableBufferFrameSizes,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, kAudioStreamPropertyVirtualFormat,
    AudioObjectAddPropertyListener, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectRemovePropertyListener, OSStatus,
};
use oxitone_core::error::{codes, OxitoneError};

use crate::props::{address, global, has};

/// Something about the output device chain changed; the monitor thread
/// decides whether to rebuild or pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    DefaultDeviceChanged,
    DeviceRemoved,
    NominalRateChanged,
    BufferSizeChanged,
    OutputFormatChanged,
}

#[derive(Clone)]
struct ListenerClient {
    sender: Sender<DeviceEvent>,
    invalidated: Arc<AtomicBool>,
}

// A stream object can disappear before unregistering its listener. Pass an
// opaque, never-reused key, so even a late notification cannot dereference
// freed state or invalidate the replacement. Never call HAL with this lock.
fn clients() -> MutexGuard<'static, BTreeMap<usize, ListenerClient>> {
    static CLIENTS: Mutex<BTreeMap<usize, ListenerClient>> = Mutex::new(BTreeMap::new());
    CLIENTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// SAFETY: HAL supplies a readable array for this call. The client value
/// identifies a registration and is never dereferenced.
unsafe extern "C" fn listener_proc(
    _object: AudioObjectID,
    count: u32,
    addresses: *const AudioObjectPropertyAddress,
    client: *mut std::ffi::c_void,
) -> OSStatus {
    if count == 0 || addresses.is_null() {
        return 0;
    }
    let registrations = clients();
    let Some(client) = registrations.get(&client.addr()) else {
        return 0;
    };
    let addresses = unsafe { std::slice::from_raw_parts(addresses, count as usize) };
    for address in addresses {
        let event = if address.mSelector == kAudioHardwarePropertyDefaultOutputDevice {
            DeviceEvent::DefaultDeviceChanged
        } else if address.mSelector == kAudioDevicePropertyDeviceIsAlive {
            DeviceEvent::DeviceRemoved
        } else if address.mSelector == kAudioDevicePropertyNominalSampleRate {
            DeviceEvent::NominalRateChanged
        } else if address.mSelector == kAudioDevicePropertyBufferFrameSize
            || address.mSelector == kAudioDevicePropertyUsesVariableBufferFrameSizes
        {
            DeviceEvent::BufferSizeChanged
        } else if (address.mSelector == kAudioStreamPropertyVirtualFormat
            && address.mScope == kAudioObjectPropertyScopeGlobal)
            || (address.mScope == kAudioObjectPropertyScopeOutput
                && (address.mSelector == kAudioDevicePropertyStreams
                    || address.mSelector == kAudioDevicePropertyPreferredChannelsForStereo))
        {
            DeviceEvent::OutputFormatChanged
        } else {
            continue;
        };
        // The previous device can remain usable when only the default changes.
        if event != DeviceEvent::DefaultDeviceChanged {
            client.invalidated.store(true, Ordering::Release);
        }
        let _ = client.sender.send(event);
    }
    0
}

struct Registration {
    object: AudioObjectID,
    address: AudioObjectPropertyAddress,
}

fn stereo_property() -> AudioObjectPropertyAddress {
    address(
        kAudioDevicePropertyPreferredChannelsForStereo,
        kAudioObjectPropertyScopeOutput,
    )
}

fn registrations(
    device: AudioObjectID,
    streams: &[AudioObjectID],
    available: impl Fn(&AudioObjectPropertyAddress) -> bool,
) -> Vec<Registration> {
    let mut registrations = vec![
        Registration {
            object: kAudioObjectSystemObject,
            address: global(kAudioHardwarePropertyDefaultOutputDevice),
        },
        Registration {
            object: device,
            address: address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput),
        },
    ];
    for address in [
        stereo_property(),
        global(kAudioDevicePropertyUsesVariableBufferFrameSizes),
    ] {
        if available(&address) {
            registrations.push(Registration {
                object: device,
                address,
            });
        }
    }
    for selector in [
        kAudioDevicePropertyDeviceIsAlive,
        kAudioDevicePropertyNominalSampleRate,
        kAudioDevicePropertyBufferFrameSize,
    ] {
        registrations.push(Registration {
            object: device,
            address: global(selector),
        });
    }
    for &stream in streams {
        registrations.push(Registration {
            object: stream,
            address: global(kAudioStreamPropertyVirtualFormat),
        });
    }
    registrations
}

/// Owns the notification context and all HAL registrations for one output.
pub(crate) struct ListenerGuard {
    registrations: Vec<Registration>,
    key: usize,
}

impl ListenerGuard {
    fn track(client: ListenerClient) -> Result<Self, OxitoneError> {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let key = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| OxitoneError::new(codes::DEVICE_UNAVAILABLE, "exhausted listener IDs"))?;
        clients().insert(key, client);
        Ok(Self {
            registrations: Vec::new(),
            key,
        })
    }

    fn handle(&self) -> *mut std::ffi::c_void {
        std::ptr::without_provenance_mut(self.key)
    }

    pub(crate) fn new(
        device: AudioObjectID,
        streams: &[AudioObjectID],
        sender: Sender<DeviceEvent>,
        invalidated: Arc<AtomicBool>,
    ) -> Result<Self, OxitoneError> {
        let mut guard = Self::track(ListenerClient {
            sender,
            invalidated,
        })?;
        for Registration { object, address } in
            registrations(device, streams, |property| has(device, property))
        {
            // SAFETY: HAL copies the address and returns our opaque key to listener_proc.
            let status = unsafe {
                AudioObjectAddPropertyListener(
                    object,
                    &address,
                    Some(listener_proc),
                    guard.handle(),
                )
            };
            if status != 0 {
                drop(guard);
                return Err(OxitoneError::new(
                    codes::DEVICE_UNAVAILABLE,
                    format!("failed to register device listener (OSStatus {status})"),
                ));
            }
            guard.registrations.push(Registration { object, address });
        }
        Ok(guard)
    }
}

impl Drop for ListenerGuard {
    fn drop(&mut self) {
        clients().remove(&self.key);
        for registration in &self.registrations {
            // SAFETY: pairs each successful `AudioObjectAddPropertyListener`.
            unsafe {
                AudioObjectRemovePropertyListener(
                    registration.object,
                    &registration.address,
                    Some(listener_proc),
                    self.handle(),
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/events.rs"]
mod tests;
