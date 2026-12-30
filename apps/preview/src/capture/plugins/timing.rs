//! Native playback and cancellable parameter sweep on a private panel fixture.
use crate::{
    app::preview::Preview,
    capture::{panel_frames, presentation, surface::Surface},
    plugin::panel::window::PluginWindow,
    workspace::windows::manager::WindowId,
};
use gpui::*;
mod display;
mod stack;
mod sweep;
mod transitions;
use display::Display;
use sweep::Sweep;

pub(crate) fn enabled() -> bool {
    panel_frames::Cadence::read().is_some()
}

pub(crate) async fn run(
    surface: &Surface,
    handle: AnyWindowHandle,
    this: &WeakEntity<Preview>,
    cx: &mut AsyncApp,
) {
    let mode = panel_frames::Cadence::read().unwrap();
    let hz = mode.requested_hz();
    let mut display = Display::new(surface, hz);
    let view = this.upgrade().unwrap();
    let stacked = std::env::var_os("OXITONE_PREVIEW_CAPTURE_PANEL_STACK").is_some();
    if stacked {
        // Corner placement needs a measured desktop even after a cold open.
        display.wait(cx, 150).await;
    }
    let panel = view.update(cx, |s, cx| {
        presentation::open_device(s, cx);
        let primary = s.plugin_windows.values().next().unwrap().clone();
        if stacked {
            stack::open(s, &primary, cx);
        } else {
            super::panel::set_size(
                &mut s.document.windows,
                WindowId::Plugin(primary.entity_id().as_u64()),
            );
        }
        primary
    });
    if let Ok(page) = std::env::var("OXITONE_PREVIEW_CAPTURE_PAGE") {
        panel.update(cx, |panel, cx| {
            assert!(panel
                .panel
                .as_ref()
                .unwrap()
                .pages
                .iter()
                .any(|p| p.id == page));
            panel.page = page;
            cx.notify();
        });
    }
    display.wait(cx, 500).await;
    Sweep::prepare(handle, &panel, &mut display, cx).await;
    let transitions = std::env::var_os("OXITONE_PREVIEW_CAPTURE_PANEL_TRANSITIONS").is_some();
    if transitions {
        transitions::check(&view, &panel, &mut display, cx).await;
    }
    display.begin();
    display.wait(cx, 750).await;
    let idle = display.finish();
    view.update(cx, |s, cx| {
        assert!(!s.playback.playing);
        s.play_from(0);
        cx.notify();
    });
    display.wait(cx, 500).await;
    // Spectrogram and loudness need enough real samples to populate their history.
    for _ in 0..200 {
        let ready = cx.update(|cx| {
            let panel = panel.read(cx);
            let plugin = &panel.details.as_ref().unwrap().info.descriptor.plugin_id;
            !crate::visualizer::is_visualizer(plugin)
                || view
                    .read(cx)
                    .visualizers
                    .state(&panel.identity)
                    .is_some_and(|s| s.ready_for_capture())
        });
        if ready {
            break;
        }
        display.wait(cx, 75).await;
    }
    let worker = |cx: &App| {
        let status = &view.read(cx).playback;
        serde_json::json!({
            "frame":status.audible, "xruns":status.xruns,
            "faults":status.faults, "worker":status.worker,
        })
    };
    let warm = cx.update(|cx| worker(cx));
    display.begin();
    display.wait(cx, 1000).await;
    let playback = display.finish();
    let before_drag = cx.update(|cx| worker(cx));
    if playback["renderMs"]["count"].as_u64().unwrap_or(0) < 2
        || cx.update(|cx| panel.read(cx).parameter_bounds.borrow().is_empty())
    {
        eprintln!("No display ticks. Use a visible, unlocked desktop or run --forced separately.");
        return;
    }
    let (sweep, revision) = cx
        .update_window(handle, |_, window, cx| {
            let state = view.read(cx);
            presentation::verify(state, cx);
            let sweep = Sweep::select(panel.read(cx));
            if stacked {
                stack::verify(state, &panel, sweep.start, cx);
            }
            let revision = state.document.view.as_ref().unwrap().revision;
            eprintln!("Panel sweep · {} · {:?}", sweep.id, sweep.start);
            super::builtin::pointer(window, sweep.start, 0, cx);
            (sweep, revision)
        })
        .unwrap();
    display.wait(cx, 50).await;
    // Pointer dispatch is asynchronous. Do not start the drag clock until
    // AppKit has delivered this one mouse-down. A missed target still fails.
    let mut wait = 50;
    while !cx.update(|cx| view.read(cx).document.plugin.gesture.is_some()) {
        assert!(wait < 500, "parameter missed the pointer");
        display.wait(cx, 10).await;
        wait += 10;
    }
    let mut changed = false;
    display.begin();
    for step in 1..=80 {
        cx.update_window(handle, |_, window, cx| {
            let edit = &view.read(cx).document.plugin;
            assert!(edit.gesture.is_some(), "parameter missed the pointer");
            changed |= sweep.value(panel.read(cx)) != sweep.original;
            panel_frames::movement(edit.stamp, || {
                super::builtin::pointer(window, sweep.at(step), 1, cx);
            });
        })
        .unwrap();
        display.wait(cx, 12).await;
    }
    let drag = display.finish();
    assert!(changed, "sweep did not project a parameter change");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
        assert!(view.read(cx).document.plugin.gesture.is_none());
        super::builtin::pointer(window, sweep.start, 2, cx);
    })
    .unwrap();
    display.wait(cx, 120).await;
    if transitions {
        cx.update(|cx| assert_eq!(sweep.value(panel.read(cx)), sweep.original));
        transitions::return_drag(handle, &view, &panel, &sweep, &mut display, cx).await;
        if stacked {
            stack::pause_and_resume(&view, &mut display, cx).await;
        }
    }
    cx.update(|cx| {
        let state = view.read(cx);
        let audio = serde_json::json!({"warm":warm,"beforeDrag":before_drag,"end":worker(cx)});
        // Preserve evidence even when an underrun fails the capture.
        eprintln!("Panel audio {audio}");
        presentation::verify(state, cx);
        assert_eq!(state.document.view.as_ref().unwrap().revision, revision);
        assert_eq!(sweep.value(panel.read(cx)), sweep.original);
        assert_eq!(state.playback.xruns, 0);
        assert_eq!(state.playback.faults, 0);
        let bounds = state
            .document
            .windows
            .bounds(WindowId::Plugin(panel.entity_id().as_u64()));
        let report = serde_json::json!({
            "audio": audio,
            "panelSize": [bounds.width, bounds.height],
            "id": std::env::var("OXITONE_PREVIEW_CAPTURE_DEVICE").unwrap(),
            "page": panel.read(cx).page,
            "section": panel.read(cx).section,
            "blockSize": state.project.as_ref().unwrap().snapshot.block_size,
            "forcedRedraw": hz.is_some(),
            "windowTransitions": transitions,
            "stacked": stacked,
            "returnedToOrigin":transitions,
            "requestedHz": hz,
            "inactiveLimitRemovedForProbe": mode.uncapped(),
            "passive": mode == panel_frames::Cadence::Passive,
            "pointerWarmupMs":wait,
            "power": format!("{:?}", cx.power_mode()),
            "sampleRate": state.project.as_ref().unwrap().snapshot.sample_rate,
            "parameter": sweep.id, "idle": idle, "playback": playback, "drag": drag,
            "xruns": state.playback.xruns, "faults": state.playback.faults,
        });
        eprintln!("Panel timings {report}");
    });
}
