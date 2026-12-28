//! Feed synthetic notification batches to the HAL listener. No device calls.
use super::*;
use crate::callback::{io_proc, CallbackState};
use coreaudio_sys::{kAudioObjectPropertyScopeInput, AudioBuffer, AudioBufferList};
use std::sync::mpsc::channel;

fn notify(client: &ListenerClient, addresses: &[AudioObjectPropertyAddress]) {
    let guard = ListenerGuard::track(client.clone()).unwrap();
    dispatch(guard.handle(), addresses);
}

fn dispatch(handle: *mut std::ffi::c_void, addresses: &[AudioObjectPropertyAddress]) {
    // SAFETY: The address slice is valid for the duration of the call.
    unsafe { listener_proc(27, addresses.len() as u32, addresses.as_ptr(), handle) };
}

#[test]
fn stream_format_change_notifies_the_monitor() {
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    notify(&client, &[global(kAudioStreamPropertyVirtualFormat)]);
    assert_eq!(
        receiver.try_recv().unwrap(),
        DeviceEvent::OutputFormatChanged
    );
    assert!(client.invalidated.load(Ordering::Acquire));
}

#[test]
fn stream_list_change_notifies_the_monitor() {
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    notify(
        &client,
        &[address(
            kAudioDevicePropertyStreams,
            kAudioObjectPropertyScopeOutput,
        )],
    );
    assert_eq!(
        receiver.try_recv().unwrap(),
        DeviceEvent::OutputFormatChanged
    );
    assert!(client.invalidated.load(Ordering::Acquire));
}

#[test]
fn remapping_the_preferred_stereo_pair_notifies_the_monitor() {
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    notify(
        &client,
        &[address(
            kAudioDevicePropertyPreferredChannelsForStereo,
            kAudioObjectPropertyScopeOutput,
        )],
    );
    assert_eq!(
        receiver.try_recv().unwrap(),
        DeviceEvent::OutputFormatChanged
    );
    assert!(client.invalidated.load(Ordering::Acquire));
}

#[test]
fn watches_each_virtual_format_and_only_the_output_stream_list() {
    let items = registrations(25, &[27, 30], |_| true);
    let watches = |id, selector, scope| {
        items
            .iter()
            .filter(|r| {
                r.object == id
                    && r.address.mSelector == selector
                    && r.address.mScope == scope
                    && r.address.mElement == 0
            })
            .count()
    };
    assert_eq!(
        watches(
            25,
            kAudioDevicePropertyPreferredChannelsForStereo,
            kAudioObjectPropertyScopeOutput
        ),
        1
    );
    assert!(!registrations(25, &[27], |_| false)
        .iter()
        .any(|r| r.address.mSelector == kAudioDevicePropertyPreferredChannelsForStereo));
    for id in [27, 30] {
        assert_eq!(
            watches(
                id,
                kAudioStreamPropertyVirtualFormat,
                kAudioObjectPropertyScopeGlobal
            ),
            1
        );
    }
    assert_eq!(
        watches(
            25,
            kAudioDevicePropertyStreams,
            kAudioObjectPropertyScopeOutput
        ),
        1
    );
    assert_eq!(
        watches(
            25,
            kAudioDevicePropertyStreams,
            kAudioObjectPropertyScopeInput
        ),
        0
    );
}

#[test]
fn a_default_change_or_unrelated_input_property_does_not_invalidate_current_pcm() {
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    notify(
        &client,
        &[
            address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput),
            address(
                kAudioDevicePropertyPreferredChannelsForStereo,
                kAudioObjectPropertyScopeInput,
            ),
            global(kAudioHardwarePropertyDefaultOutputDevice),
            global(0),
        ],
    );
    assert_eq!(
        receiver.try_recv().unwrap(),
        DeviceEvent::DefaultDeviceChanged
    );
    assert!(receiver.try_recv().is_err());
    assert!(!client.invalidated.load(Ordering::Acquire));
}

#[test]
fn invalidation_mutes_even_when_sample_width_and_buffer_shape_stay_the_same() {
    let _guard = oxitone_dsp::ftz::FtzGuard::new();
    for selector in [
        kAudioStreamPropertyVirtualFormat,
        kAudioDevicePropertyNominalSampleRate,
        kAudioDevicePropertyDeviceIsAlive,
        kAudioDevicePropertyBufferFrameSize,
        kAudioDevicePropertyUsesVariableBufferFrameSizes,
    ] {
        let (sender, receiver) = channel();
        let mut state = CallbackState::new(Box::new(|out| out.fill(0.25)), 2, 128);
        let client = ListenerClient {
            sender,
            invalidated: state.invalidated.clone(),
        };
        let mut data = [0.0f32; 256];
        let mut list = AudioBufferList {
            mNumberBuffers: 1,
            mBuffers: [AudioBuffer {
                mNumberChannels: 2,
                mDataByteSize: 1024,
                mData: data.as_mut_ptr().cast(),
            }],
        };
        // SAFETY: state and the complete output list live through both calls,
        // and the callback has exclusive use of the data while it runs.
        let mut render = || unsafe {
            io_proc(
                25,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                &mut list,
                std::ptr::null(),
                std::ptr::from_mut(&mut state).cast(),
            )
        };
        assert_eq!(render(), 0);
        assert_eq!(data, [0.25; 256]);
        notify(&client, &[global(selector)]);
        assert!(receiver.try_recv().is_ok());
        assert_eq!(render(), 0);
        assert_eq!(data, [0.; 256]);
    }
}

#[test]
fn late_notifications_from_removed_streams_cannot_touch_the_new_listener() {
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    let old = ListenerGuard::track(client.clone()).unwrap();
    let stale = old.handle();
    drop(old);
    let current = ListenerGuard::track(client.clone()).unwrap();
    let addresses = [global(kAudioStreamPropertyVirtualFormat)];
    dispatch(stale, &addresses);
    assert!(receiver.try_recv().is_err());
    assert!(!client.invalidated.load(Ordering::Acquire));
    dispatch(current.handle(), &addresses);
    assert_eq!(
        receiver.try_recv().unwrap(),
        DeviceEvent::OutputFormatChanged
    );
    assert!(client.invalidated.load(Ordering::Acquire));
}

#[test]
fn variable_callback_size_notifications_are_optional_and_invalidate_output() {
    let selector = kAudioDevicePropertyUsesVariableBufferFrameSizes;
    let watches = |present| {
        registrations(25, &[27], |property| {
            present && property.mSelector == selector
        })
        .into_iter()
        .filter(|r| {
            r.object == 25
                && r.address.mSelector == selector
                && r.address.mScope == kAudioObjectPropertyScopeGlobal
        })
        .count()
    };
    assert_eq!(watches(true), 1);
    assert_eq!(watches(false), 0);
    let (sender, receiver) = channel();
    let client = ListenerClient {
        sender,
        invalidated: Arc::new(AtomicBool::new(false)),
    };
    notify(&client, &[global(selector)]);
    assert_eq!(receiver.try_recv().unwrap(), DeviceEvent::BufferSizeChanged);
    assert!(client.invalidated.load(Ordering::Acquire));
}
