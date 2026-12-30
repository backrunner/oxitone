//! Exercise a cached device with a changing number of text layouts and hit
//! regions before it. Ordinary screenshots refresh every view and miss this.
use super::{Display, PluginWindow, Preview, Sweep};
use crate::workspace::windows::manager::WindowId;
use gpui::{AnyWindowHandle, AppContext, AsyncApp, Entity};

pub(super) async fn check(
    view: &Entity<Preview>,
    panel: &Entity<PluginWindow>,
    display: &mut Display<'_>,
    cx: &mut AsyncApp,
) {
    let state = cx.update(|cx| {
        let w = &view.read(cx).document.windows;
        (w.mixer_open, w.piano_open)
    });
    for cycle in 0..4 {
        // The foreground panel has the same bounds throughout. Its original
        // display list now starts after the mixer and piano roll.
        view.update(cx, |s, cx| {
            let w = &mut s.document.windows;
            w.mixer_open = true;
            w.piano_open = cycle % 2 == 0;
            w.focus(WindowId::Plugin(panel.entity_id().as_u64()));
            panel.update(cx, |_, cx| cx.notify());
            cx.notify();
        });
        display.wait(cx, 110).await;
        view.update(cx, |s, cx| {
            s.document.windows.mixer_open = false;
            s.document.windows.piano_open = false;
            cx.notify();
        });
        display.wait(cx, 110).await;
        // Requesting keyboard focus switches an idle device to a live view.
        // Refresh just the owner so we exercise real retained-frame replay.
        view.update(cx, |_, cx| {
            panel.update(cx, |p, _| p.request_focus = true);
            cx.notify();
        });
        display.wait(cx, 110).await;
        cx.update(|cx| {
            let p = panel.read(cx);
            assert!(!p.request_focus && !p.parameter_bounds.borrow().is_empty());
            assert!(!view.read(cx).playback.playing);
        });
        eprintln!("Panel transition verified · {}", cycle + 1);
    }
    view.update(cx, |s, cx| {
        s.document.windows.mixer_open = state.0;
        s.document.windows.piano_open = state.1;
        cx.notify();
    });
    display.wait(cx, 160).await;
}

/// Release on the exact starting point. Unlike Escape, this takes the normal
/// mouse-up path, including conversion from fractions back to engine units.
pub(super) async fn return_drag(
    handle: AnyWindowHandle,
    view: &Entity<Preview>,
    panel: &Entity<PluginWindow>,
    sweep: &Sweep,
    display: &mut Display<'_>,
    cx: &mut AsyncApp,
) {
    let pointer = |at, kind, cx: &mut AsyncApp| {
        cx.update_window(handle, |_, w, cx| {
            super::super::builtin::pointer(w, at, kind, cx)
        })
        .unwrap();
    };
    pointer(sweep.start, 0, cx);
    display.wait(cx, 75).await;
    pointer(sweep.at(5), 1, cx);
    display.wait(cx, 90).await;
    cx.update(|cx| {
        assert!(view.read(cx).document.plugin.gesture.is_some());
        assert_ne!(sweep.value(panel.read(cx)), sweep.original);
    });
    pointer(sweep.start, 1, cx);
    display.wait(cx, 75).await;
    pointer(sweep.start, 2, cx);
    display.wait(cx, 120).await;
    cx.update(|cx| {
        let s = view.read(cx);
        assert!(s.document.plugin.gesture.is_none());
        assert!(!panel.read(cx).projecting());
        assert!(s.document.pending.is_none());
        assert_eq!(
            sweep.value(panel.read(cx)).to_bits(),
            sweep.original.to_bits()
        );
    });
    eprintln!("Panel return drag verified · {}", sweep.id);
}
