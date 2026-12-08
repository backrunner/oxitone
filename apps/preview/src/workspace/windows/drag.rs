//! AppKit window movement and traffic-light metrics stay outside title layout and document controls.
use gpui::*;

#[cfg(target_os = "macos")]
#[allow(
    unexpected_cfgs,
    reason = "objc 0.2 macros check the legacy cargo-clippy feature"
)]
pub(crate) fn traffic_light_button_size() -> Size<Pixels> {
    use objc::{class, msg_send, rc::autoreleasepool, runtime::Object, sel, sel_impl};

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CgPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CgSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CgRect {
        origin: CgPoint,
        size: CgSize,
    }
    // SAFETY: Matches AppKit's 64-bit CGRect/NSRect layout and ObjC encoding.
    unsafe impl objc::Encode for CgRect {
        fn encode() -> objc::Encoding {
            unsafe { objc::Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
        }
    }

    const CLOSE_BUTTON: usize = 0;
    // NSWindowStyleMask: Titled | Closable | Miniaturizable | Resizable | FullSizeContentView.
    const STYLE_MASK: usize = 1 | 2 | 4 | 8 | (1 << 15);
    let fallback = size(px(14.), px(14.));
    autoreleasepool(|| {
        // SAFETY: Called on the UI thread during window setup; AppKit returns an autoreleased
        // standard close button whose frame reflects the active macOS version's chrome metrics.
        unsafe {
            let button: *mut Object = msg_send![
                class!(NSWindow),
                standardWindowButton: CLOSE_BUTTON
                forStyleMask: STYLE_MASK
            ];
            if button.is_null() {
                return fallback;
            }
            let frame: CgRect = msg_send![button, frame];
            let width = frame.size.width as f32;
            let height = frame.size.height as f32;
            let max_dim = crate::ui::tokens::size::TITLEBAR;
            if width.is_finite()
                && height.is_finite()
                && width > 0.
                && height > 0.
                && width < max_dim
                && height < max_dim
            {
                size(px(width), px(height))
            } else {
                fallback
            }
        }
    })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn traffic_light_button_size() -> Size<Pixels> {
    size(px(14.), px(14.))
}

#[cfg(target_os = "macos")]
#[allow(
    unexpected_cfgs,
    reason = "objc 0.2 macros check the legacy cargo-clippy feature"
)]
pub(crate) fn start_drag(window: &Window, cx: &App) {
    use objc::{class, msg_send, rc::StrongPtr, runtime::Object, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // GPUI's pinned macOS start_window_move is a no-op. AppKit provides native
    // dragging/snap behavior for the entire custom header via the current event.
    // SAFETY: this is called only on the UI thread with a live GPUI NSView.
    // Retain both objects until the foreground task finishes; never store borrowed
    // native pointers. Schedule outside GPUI dispatch, since AppKit runs a nested loop.
    unsafe {
        let view = handle.ns_view.as_ptr().cast::<Object>();
        let native_window: *mut Object = msg_send![view, window];
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let event: *mut Object = msg_send![app, currentEvent];
        if native_window.is_null() || event.is_null() {
            return;
        }
        let native_window = StrongPtr::retain(native_window);
        let event = StrongPtr::retain(event);
        cx.foreground_executor()
            .spawn(async move {
                let _: () = msg_send![*native_window, performWindowDragWithEvent: *event];
            })
            .detach();
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn start_drag(window: &Window, _: &App) {
    window.start_window_move();
}
