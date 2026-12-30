//! Opt-in developer capture of the real GPUI window, even without display-link ticks.
//! Never changes system appearance. Only explicit DAW smoke edits its disposable source fixture.
use crate::app::preview::Preview;
use gpui::*;

pub use super::presentation::window_size;

#[cfg(target_os = "macos")]
pub fn schedule(window: &Window, cx: &mut Context<Preview>) {
    use crate::capture::surface::Surface;
    let Some(path) = std::env::var_os("OXITONE_PREVIEW_CAPTURE") else {
        return;
    };
    if let Ok(mode) = std::env::var("OXITONE_PREVIEW_CAPTURE_DESKTOP") {
        super::desktop::schedule(mode, path, window, cx);
        return;
    }
    super::desktop::create_empty(window, cx);
    let appearance = std::env::var("OXITONE_PREVIEW_APPEARANCE").unwrap_or_default();
    let navigation = std::env::var("OXITONE_PREVIEW_CAPTURE_NAVIGATION").is_ok_and(|v| v == "1");
    let plugin = std::env::var("OXITONE_PREVIEW_CAPTURE_PLUGIN").unwrap_or_default();
    let mixer = std::env::var("OXITONE_PREVIEW_CAPTURE_MIXER").unwrap_or_default();
    let transport = crate::capture::daw::transport::enabled();
    let daw = crate::capture::daw::daw::enabled();
    let builtin = std::env::var("OXITONE_PREVIEW_CAPTURE_BUILTIN").unwrap_or_default();
    let watch = !plugin.is_empty()
        && std::env::var("OXITONE_PREVIEW_CAPTURE_WATCH").is_ok_and(|v| v == "1");
    assert!(
        !transport || (!navigation && plugin.is_empty() && mixer.is_empty()),
        "transport capture must run separately from other capture modes"
    );
    let revision = super::timing::revision();
    let wait_for_save = std::env::var_os("OXITONE_PREVIEW_CAPTURE_SAVED").is_some();
    let window_handle = window.window_handle();
    let Some(surface) = Surface::new(window) else {
        return;
    };
    cx.spawn(async move |this, cx| {
        surface.appearance(&appearance);
        let mut closed = None;
        let mut ready_frames = 0;
        let mut transport_smoke = crate::capture::daw::transport::Smoke::default();
        let mut daw_smoke = crate::capture::daw::daw::Smoke::default();
        let mut view_menu_smoke = crate::capture::daw::view_menu::Smoke::default();
        let mut studio_smoke = crate::capture::daw::studio::Smoke::default();
        let mut sample_smoke = crate::capture::editing::samples::Smoke::default();
        let mut clipboard_smoke = crate::capture::editing::note_clipboard::Smoke::default();
        let mut code_smoke = crate::capture::daw::code::Smoke::default();
        let mut starter = crate::capture::daw::starter::Smoke::default();
        let mut builtin_smoke = crate::capture::plugins::builtin::Smoke::default();
        let mut watch_state = String::new();
        let mut scenario = super::navigation::Scenario::new(navigation);
        let mut settled_frames = 0;
        let timing = super::timing::Timing::read(daw || !builtin.is_empty(), watch);
        for _ in 0..timing.ticks {
            let due = std::time::Instant::now() + timing.interval;
            cx.background_executor().timer(timing.interval).await;
            let wake = std::time::Instant::now();
            let Ok((current, reached)) = this.update(cx, |this, _| {
                (
                    super::presentation::ready_revision(this, wait_for_save),
                    timing.reached(this),
                )
            }) else {
                return;
            };
            super::tape_frames::present(due, wake, || {
                let _ = cx.update_window(window_handle, |_, window, _| window.refresh());
                (std::time::Instant::now(), surface.redraw())
            });
            if current.is_some() {
                ready_frames += 1;
            }
            if ready_frames == 1 {
                if super::plugins::timing::enabled() {
                    super::plugins::timing::run(&surface, window_handle, &this, cx).await;
                    surface.close();
                    return;
                }
                let start = timing.start();
                this.update(cx, |view, cx| super::presentation::prepare(view, cx, start))
                    .unwrap();
            }
            if ready_frames >= 4 && crate::capture::scroll::enabled() {
                crate::capture::scroll::run(&surface, window_handle, &this, cx).await;
                surface.close();
                return;
            }
            if ready_frames == 1 && (daw || navigation || transport) {
                this.update(cx, super::presentation::prepare_gestures)
                    .unwrap();
            }
            if !mixer.is_empty() {
                this.update(cx, |this, cx| {
                    crate::capture::mixer::mixer::step(this, ready_frames, &mixer, cx)
                })
                .unwrap();
            }
            if !plugin.is_empty() {
                // Let AppKit finish presenting/closing between lifecycle steps.
                // Closing in the creation dispatch leaves GPUI's initial native draw queued.
                if ready_frames == 2 {
                    this.update(cx, |this, cx| {
                        crate::capture::plugins::lifecycle::open(this, &plugin, cx)
                    })
                    .unwrap()
                } else if ready_frames == 6 {
                    closed = Some(
                        this.update(cx, |this, cx| {
                            crate::capture::plugins::lifecycle::close_effect(this, cx)
                        })
                        .unwrap(),
                    );
                } else if ready_frames == 8 {
                    this.update(cx, |this, cx| {
                        crate::capture::plugins::lifecycle::reopen(
                            this,
                            closed.take().unwrap(),
                            &plugin,
                            cx,
                        )
                    })
                    .unwrap();
                    eprintln!("Preview plugin windows opened");
                }
            }
            if watch && ready_frames >= 8 {
                let state = this
                    .update(cx, |this, cx| {
                        crate::capture::plugins::watch::state(this, cx)
                    })
                    .unwrap();
                if state != watch_state {
                    eprintln!("Preview panel-watch state {state}");
                    watch_state = state;
                }
            }
            if !plugin.is_empty() {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(entity) = this.upgrade() {
                        let plugins: Vec<_> =
                            entity.read(cx).plugin_windows.values().cloned().collect();
                        crate::capture::plugins::lifecycle::navigate(
                            &plugins,
                            &plugin,
                            ready_frames,
                            window,
                            cx,
                        );
                    }
                })
                .unwrap();
            }
            if let Some(scenario) = &mut scenario {
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        scenario.step(ready_frames, &view, window, cx);
                    }
                });
            }
            if !mixer.is_empty() {
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        crate::capture::mixer::mixer::keyboard(ready_frames, &view, window, cx);
                    }
                });
            }
            if transport {
                assert!(
                    !daw,
                    "DAW capture must run separately from transport capture"
                );
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        transport_smoke.step(ready_frames, &view, window, cx);
                    }
                })
                .unwrap();
            }
            if daw {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        daw_smoke.step(ready_frames, &view, window, cx);
                    }
                })
                .unwrap();
            }
            if daw && daw_smoke.complete() && !view_menu_smoke.complete() {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        view_menu_smoke.step(&view, window, cx);
                    }
                })
                .unwrap();
            }
            if !builtin.is_empty() {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        builtin_smoke.step(&builtin, &view, window, cx);
                    }
                })
                .unwrap();
            }
            if daw && daw_smoke.complete() && view_menu_smoke.complete() && !studio_smoke.complete()
            {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        studio_smoke.step(&view, window, cx);
                    }
                })
                .unwrap();
            }
            if daw && daw_smoke.complete() && !sample_smoke.complete() {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        sample_smoke.step(&view, window, cx);
                    }
                })
                .unwrap();
            }
            if daw && daw_smoke.complete() && sample_smoke.complete() && !clipboard_smoke.complete()
            {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        clipboard_smoke.step(&view, window, cx);
                    }
                })
                .unwrap();
            }
            let run_code = daw && daw_smoke.complete() && clipboard_smoke.complete();
            if !starter.complete() || (run_code && !code_smoke.complete()) {
                cx.update_window(window_handle, |_, window, cx| {
                    if let Some(view) = this.upgrade() {
                        if starter.complete() {
                            code_smoke.step(&view, window, cx);
                        } else {
                            starter.step(ready_frames, &view, window, cx);
                        }
                    }
                })
                .unwrap();
            }
            if ready_frames >= if transport { 36 } else { 14 }
                && reached
                && current.is_some_and(|v| v >= revision)
                && (!daw || daw_smoke.complete())
                && view_menu_smoke.complete()
                && studio_smoke.complete()
                && sample_smoke.complete()
                && clipboard_smoke.complete()
                && code_smoke.complete()
                && starter.complete()
                && scenario.as_ref().is_none_or(|smoke| smoke.complete())
                && (builtin.is_empty() || builtin_smoke.complete())
            {
                // Let the final workspace transition reach the native surface before capture.
                settled_frames += 1;
                if settled_frames < 4 {
                    continue;
                }
                if !plugin.is_empty() {
                    cx.update_window(window_handle, |_, window, cx| {
                        let view = this.upgrade().unwrap();
                        super::plugins::lifecycle::verify(view.read(cx), &plugin, window, cx)
                    })
                    .unwrap();
                }
                this.update(cx, |view, cx| super::presentation::verify(view, cx))
                    .unwrap();
                cx.update(|cx| builtin_smoke.verify_toolbar(cx));
                let result = surface.save(path, cx).await;
                match result {
                    Ok(()) => eprintln!("Preview capture saved"),
                    Err(error) => eprintln!("Preview capture failed: {error}"),
                }
                // Exercise the main window's native close callback with details still open.
                if starter.enabled() {
                    cx.update_window(window_handle, |_, window, cx| {
                        starter.finish(&this.upgrade().unwrap(), window, cx)
                    })
                    .unwrap();
                    super::daw::starter_input::check_close(&this, cx).await;
                } else if std::env::var_os("OXITONE_PREVIEW_CAPTURE_UI_REVIEW").is_some() {
                    this.update(cx, |this, cx| this.save_and_close(cx)).unwrap();
                } else {
                    surface.close();
                }
                return;
            }
        }
        eprintln!("Preview capture timed out waiting for a valid project/revision");
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}

#[cfg(not(target_os = "macos"))]
pub fn schedule(_: &Window, _: &mut Context<Preview>) {}
