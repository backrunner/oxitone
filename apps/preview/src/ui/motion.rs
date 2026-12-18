//! Read the platform display preference on the UI thread. GPUI also has an
//! application-level override, independent of the macOS accessibility setting.

pub(crate) fn reduced(cx: &gpui::App) -> bool {
    cx.reduce_motion() || platform_reduced()
}

#[cfg(target_os = "macos")]
#[allow(
    unexpected_cfgs,
    reason = "objc 0.2 checks for the legacy cargo-clippy feature"
)]
fn platform_reduced() -> bool {
    use objc::{
        class, msg_send,
        rc::autoreleasepool,
        runtime::{Object, BOOL, NO},
        sel, sel_impl,
    };
    // SAFETY: NSWorkspace's shared instance is borrowed on the main thread.
    // The selector returns an Objective-C BOOL, available on all supported systems.
    autoreleasepool(|| unsafe {
        let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let value: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        value != NO
    })
}

#[cfg(not(target_os = "macos"))]
fn platform_reduced() -> bool {
    false
}
