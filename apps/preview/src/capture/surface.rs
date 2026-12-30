//! UI-thread-only native handles used by opt-in screenshots, never by audio.
#![allow(
    unexpected_cfgs,
    reason = "objc macros check the legacy cargo-clippy feature"
)]
use gpui::*;
use objc::{class, msg_send, rc::StrongPtr, runtime::Object, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub struct Surface {
    view: StrongPtr,
    number: isize,
    activity: StrongPtr,
}
impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: beginActivityWithOptions:reason: returned this retained token on the UI executor.
        unsafe {
            let info: *mut Object = msg_send![class!(NSProcessInfo), processInfo];
            let _: () = msg_send![info,endActivity:*self.activity];
        }
    }
}

impl Surface {
    pub fn new(window: &Window) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: GPUI owns a live NSView on the UI thread; retain it for this capture task.
        unsafe {
            let view = StrongPtr::retain(handle.ns_view.as_ptr().cast::<Object>());
            let native: *mut Object = msg_send![*view, window];
            let number = msg_send![native, windowNumber];
            // Screenshots are user-initiated work even while another window has focus.
            // NSActivityUserInitiatedAllowingIdleSystemSleep does not keep the Mac awake.
            let options = 0x00ff_ffff_u64 & !(1 << 20);
            let info: *mut Object = msg_send![class!(NSProcessInfo), processInfo];
            let reason: *mut Object = msg_send![class!(NSString),stringWithUTF8String:c"Oxitone UI verification".as_ptr()];
            let token: *mut Object = msg_send![info,beginActivityWithOptions:options reason:reason];
            Some(Self {
                view,
                number,
                activity: StrongPtr::retain(token),
            })
        }
    }
    pub fn appearance(&self, value: &str) {
        let name = match value {
            "light" => Some(c"NSAppearanceNameAqua"),
            "dark" => Some(c"NSAppearanceNameDarkAqua"),
            "" => None,
            _ => panic!("OXITONE_PREVIEW_APPEARANCE must be light or dark"),
        };
        // SAFETY: called on the UI executor outside GPUI dispatch; appearance is window-local.
        unsafe {
            if let Some(name) = name {
                let native: *mut Object = msg_send![*self.view, window];
                let string: *mut Object =
                    msg_send![class!(NSString), stringWithUTF8String: name.as_ptr()];
                let appearance: *mut Object =
                    msg_send![class!(NSAppearance), appearanceNamed: string];
                let _: () = msg_send![native, setAppearance: appearance];
            }
        }
    }
    /// Return the boundary between the native redraw and the screenshot flush.
    pub fn redraw(&self) -> std::time::Instant {
        // SAFETY: retained NSView, invoked outside all GPUI borrows on the UI executor.
        unsafe {
            let native: *mut Object = msg_send![*self.view, window];
            if native.is_null() {
                return std::time::Instant::now();
            }
            let layer: *mut Object = msg_send![*self.view, layer];
            let _: () = msg_send![*self.view, displayLayer: layer];
            let displayed = std::time::Instant::now();
            // Capture runs without a live display link on locked desktops. Commit the
            // transaction used by GPUI's displayLayer path before the system screenshot.
            let _: () = msg_send![class!(CATransaction), flush];
            displayed
        }
    }
    /// Reap the capture process without parking a shared Apple dispatch worker
    /// in wait4. Keep the UI event loop available while the WindowServer works.
    pub async fn save(&self, path: std::ffi::OsString, cx: &AsyncApp) -> std::io::Result<()> {
        let image = super::window_image::WindowImage::new(std::path::Path::new(&path))?;
        let mut capture = std::process::Command::new("/usr/sbin/screencapture")
            .args(["-x", "-o", "-t", "png", "-l", &self.number.to_string()])
            .arg(&image.path)
            .spawn()?;
        let start = std::time::Instant::now();
        let mut completed = None;
        loop {
            if let Some(status) = capture.try_wait()? {
                if !status.success() {
                    return Err(std::io::Error::other(format!(
                        "Window capture exited with {status}"
                    )));
                }
                break;
            }
            if completed.is_none() && image.written() {
                completed = Some(std::time::Instant::now());
            }
            if completed.is_some_and(|at| at.elapsed().as_secs() >= 3) {
                eprintln!("Closing delayed screencapture helper after PNG completion");
                let _ = capture.kill();
                capture.wait()?;
                break;
            }
            if start.elapsed() > std::time::Duration::from_secs(55) {
                let _ = capture.kill();
                let _ = capture.wait();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "Window capture timed out",
                ));
            }
            cx.background_executor()
                .timer(std::time::Duration::from_millis(50))
                .await;
        }
        cx.background_executor()
            .spawn(async move { image.publish() })
            .await
    }

    pub fn close(&self) {
        // SAFETY: UI executor, outside GPUI borrows; AppKit runs the normal should-close path.
        unsafe {
            let native: *mut Object = msg_send![*self.view, window];
            let _: () = msg_send![native, performClose: std::ptr::null_mut::<Object>()];
        }
    }
}
