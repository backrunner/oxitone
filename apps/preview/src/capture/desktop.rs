//! Observe the standalone start, error and confirmation screens without granting trust.
use super::surface::Surface;
use crate::{
    app::preview::Preview,
    desktop::{Action, Template},
};
use gpui::*;
use std::{ffi::OsString, time::Duration};

/// Use the welcome screen and packaged service, substituting just the system save panel.
pub(super) fn create_empty(window: &Window, cx: &mut Context<Preview>) {
    let Some(path) = std::env::var_os("OXITONE_PREVIEW_CAPTURE_NEW") else {
        return;
    };
    assert_eq!(
        std::env::var("OXITONE_PREVIEW_SIMULATED").as_deref(),
        Ok("1")
    );
    assert!(std::env::var_os("OXITONE_PREVIEW_CAPTURE_EMPTY").is_some());
    let path = std::path::PathBuf::from(path);
    assert!(path.is_absolute() && !path.exists());
    let handle = window.window_handle();
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(250))
            .await;
        cx.update_window(handle, |_, window, cx| {
            let folder = path.extension().is_none();
            window.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
            if folder {
                window.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
            }
            for (key, expected) in [
                ("right", Template::Empty),
                ("left", Template::Starter),
                ("right", Template::Empty),
            ] {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                this.update(cx, |s, _| {
                    let d = s.desktop.as_ref().unwrap();
                    assert_eq!(d.template, expected);
                    assert_eq!(d.selection, Some(usize::from(folder)));
                })
                .unwrap();
            }
            this.update(cx, |s, cx| {
                let d = s.desktop.as_mut().unwrap();
                let action = if folder { Action::Folder } else { Action::New };
                d.select(action, path);
                assert!(d.loading.is_some(), "{:?}", d.error);
                cx.notify();
            })
            .unwrap();
        })
        .unwrap();
    })
    .detach();
}

pub(super) fn schedule(mode: String, path: OsString, window: &Window, cx: &mut Context<Preview>) {
    let surface = Surface::new(window).expect("AppKit window for desktop capture");
    let handle = window.window_handle();
    cx.spawn(async move |this, cx| {
        surface.appearance(&std::env::var("OXITONE_PREVIEW_APPEARANCE").unwrap_or_default());
        if matches!(mode.as_str(), "loading" | "launched") {
            // Capture the real opening frame. Never inject a sleep into project creation.
            this.update(cx, |s, _| {
                assert!(s.desktop.as_ref().unwrap().loading.is_some())
            })
            .unwrap();
            // Launch Services does not inherit the caller's window capture permissions.
            if mode == "loading" {
                for _ in 0..3 {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    let _ = cx.update_window(handle, |_, w, _| w.refresh());
                    surface.redraw();
                }
                surface.save(path, cx).await.expect("opening window");
            }
            for _ in 0..300 {
                if this
                    .update(cx, |s, _| {
                        let desktop = s.desktop.as_ref().unwrap();
                        assert!(desktop.error.is_none(), "{:?}", desktop.error);
                        desktop.loading.is_none() && s.document_ready()
                    })
                    .unwrap()
                {
                    eprintln!("Desktop {mode} verified");
                    surface.close();
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
            }
            panic!("loading indicator did not give way to a ready document");
        }
        if mode == "recent" {
            this.update(cx, |s, cx| {
                let d = s.desktop.as_mut().unwrap();
                d.recent = [
                    "Harbor Lights.oxi",
                    "Live set",
                    "Ideas/sequence.ts",
                    "Recordings/Session B.oxi",
                ]
                .map(|name| std::path::Path::new("/Music/Projects").join(name))
                .to_vec();
                cx.notify();
            })
            .unwrap();
        }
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
            if mode == "recent" && index == 3 {
                cx.update_window(handle, |_, w, cx| {
                    for key in ["tab", "down", "down", "down", "enter", "enter"] {
                        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    }
                    this.update(cx, |s, _| {
                        let d = s.desktop.as_ref().unwrap();
                        assert_eq!(d.requested.as_ref(), d.recent.first());
                        assert!(d.loading.is_none());
                    })
                    .unwrap();
                    w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                })
                .unwrap();
            }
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
                    "welcome" | "recent" => {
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
