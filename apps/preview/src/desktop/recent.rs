//! Keep regular desktop projects in the system recent-documents list. Never add extraction paths.
#![allow(
    unexpected_cfgs,
    reason = "objc 0.2 checks for the legacy cargo-clippy feature"
)]
#[cfg(target_os = "macos")]
use objc::{class, msg_send, rc::autoreleasepool, runtime::Object, sel, sel_impl};
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
pub fn projects() -> Vec<PathBuf> {
    // SAFETY: AppKit's shared document controller and returned URLs are borrowed on the
    // main thread. Copy each path before draining the autorelease pool.
    autoreleasepool(|| unsafe {
        let controller: *mut Object =
            msg_send![class!(NSDocumentController), sharedDocumentController];
        let urls: *mut Object = msg_send![controller, recentDocumentURLs];
        let count: usize = msg_send![urls, count];
        (0..count.min(4))
            .filter_map(|index| {
                let url: *mut Object = msg_send![urls, objectAtIndex: index];
                let path: *const std::ffi::c_char = msg_send![url, fileSystemRepresentation];
                (!path.is_null()).then(|| {
                    use std::os::unix::ffi::OsStrExt;
                    PathBuf::from(std::ffi::OsStr::from_bytes(
                        std::ffi::CStr::from_ptr(path).to_bytes(),
                    ))
                })
            })
            .collect()
    })
}

#[cfg(target_os = "macos")]
pub fn remember(path: &Path) {
    let Ok(bytes) = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()) else {
        return;
    };
    // SAFETY: main thread. NSString copies the NUL-terminated path and the controller
    // retains the URL as needed. Neither Objective-C object escapes this pool in Rust.
    autoreleasepool(|| unsafe {
        let string: *mut Object = msg_send![class!(NSString), stringWithUTF8String: bytes.as_ptr()];
        if !string.is_null() {
            let url: *mut Object = msg_send![class!(NSURL), fileURLWithPath: string];
            let controller: *mut Object =
                msg_send![class!(NSDocumentController), sharedDocumentController];
            let _: () = msg_send![controller, noteNewRecentDocumentURL: url];
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn projects() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
pub fn remember(_: &Path) {}
