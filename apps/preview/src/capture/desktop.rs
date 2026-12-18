//! Observe the standalone start, error and confirmation screens without granting trust.
use super::surface::Surface;
use crate::app::preview::Preview;
use gpui::*;
use std::{ffi::OsString, time::Duration};

pub(super) fn schedule(mode: String, path: OsString, window: &Window, cx: &mut Context<Preview>) {
    let surface = Surface::new(window).expect("AppKit window for desktop capture");
    let handle = window.window_handle();
    cx.spawn(async move |this, cx| {
        surface.appearance(&std::env::var("OXITONE_PREVIEW_APPEARANCE").unwrap_or_default());
        let mut settled = 0;
        let drop = if mode == "drop" {
            Some(std::path::PathBuf::from(
                std::env::var_os("OXITONE_PREVIEW_CAPTURE_DROP").unwrap(),
            ))
        } else {
            None
        };
        for index in 0..200 {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            if let Some(target) = &drop {
                if (4..=6).contains(&index) {
                    let _ = cx.update_window(handle, |_, window, cx| {
                        let viewport = window.viewport_size();
                        let position = point(viewport.width * 0.5, viewport.height * 0.5);
                        let event = match index {
                            4 => FileDropEvent::Entered {
                                position,
                                paths: ExternalPaths([target.clone()].into_iter().collect()),
                            },
                            5 => FileDropEvent::Pending { position },
                            _ => FileDropEvent::Submit { position },
                        };
                        window.dispatch_event(PlatformInput::FileDrop(event), cx);
                    });
                }
            }
            let Ok(matches) = this.update(cx, |view, _| {
                let service = view.desktop.as_ref().expect("standalone desktop");
                assert!(view.document.view.is_none() && view.project.is_none());
                match mode.as_str() {
                    "welcome" => {
                        service.loading.is_none()
                            && service.requested.is_none()
                            && service.error.is_none()
                    }
                    "drop" => {
                        service.requested.as_ref() == drop.as_ref()
                            && service.loading.is_none()
                            && service.error.is_none()
                    }
                    "trust" | "finder" => service.requested.is_some() && service.loading.is_none(),
                    "error" => service.error.is_some() && service.loading.is_none(),
                    _ => panic!("Unknown desktop capture mode"),
                }
            }) else {
                return;
            };
            settled = if matches { settled + 1 } else { 0 };
            let _ = cx.update_window(handle, |_, window, _| window.refresh());
            surface.redraw();
            if settled < 9 {
                continue;
            }
            // Launch Services does not inherit the invoking terminal's screen capture
            // access. Verify the exact document at the trust prompt without requesting it.
            if mode == "finder" {
                if let Ok(Some(requested)) =
                    this.update(cx, |view, _| view.desktop.as_ref()?.requested.clone())
                {
                    eprintln!("Finder confirmation presented for {}", requested.display());
                }
                surface.close();
                return;
            }
            match surface.save(path, cx).await {
                Ok(()) => eprintln!("Desktop {mode} verified"),
                Err(error) => eprintln!("Desktop capture failed for {mode}: {error}"),
            }
            surface.close();
            return;
        }
        eprintln!("Timed out waiting for desktop {mode}");
        cx.update(|cx| cx.quit());
    })
    .detach();
}
