//! Four live panels on the same channel. Each window keeps an exposed
//! corner while the active one receives the same probe as a single device.
use super::{PluginWindow, Preview};
use crate::{
    plugin::details::DetailTarget,
    workspace::windows::manager::{WindowBounds, WindowId},
};
use gpui::{App, AsyncApp, Context, Entity, Pixels, Point};

fn window(panel: &Entity<PluginWindow>) -> WindowId {
    WindowId::Plugin(panel.entity_id().as_u64())
}

pub(super) fn open(view: &mut Preview, active: &Entity<PluginWindow>, cx: &mut Context<Preview>) {
    let owner = active.read(cx).target.owner().to_owned();
    let viewport = view.document.windows.desktop.get().size;
    let width = 766.;
    let height = 610.;
    let right = f32::from(viewport.width) - width;
    let bottom = f32::from(viewport.height) - height;
    assert!(right > 64. && bottom > 64.);
    for (index, (x, y)) in [(0., 0.), (right, 0.), (0., bottom), (right, bottom)]
        .into_iter()
        .enumerate()
    {
        let target = if index == 0 {
            DetailTarget::Instrument(owner.clone())
        } else {
            DetailTarget::ChannelInsert(owner.clone(), index - 1)
        };
        let entity = view.open_plugin(target, cx).expect("missing stack device");
        view.document.windows.set_bounds(
            window(&entity),
            WindowBounds {
                x,
                y,
                width,
                height,
            },
        );
    }
    view.document.windows.focus(window(active));
    cx.notify();
}

pub(super) fn verify(view: &Preview, active: &Entity<PluginWindow>, at: Point<Pixels>, cx: &App) {
    let windows = &view.document.windows;
    assert_eq!(view.plugin_windows.len(), 4);
    assert_eq!(windows.front(), Some(window(active)));
    assert_eq!(windows.hit(at), Some(window(active)));
    let mut seen = Vec::new();
    for panel in view.plugin_windows.values() {
        let plugin = panel.read(cx);
        assert!(!plugin.parameter_bounds.borrow().is_empty());
        let id = plugin
            .details
            .as_ref()
            .unwrap()
            .info
            .descriptor
            .plugin_id
            .as_str();
        match id {
            "oxitone.spectrum" => assert!(view
                .visualizers
                .state(&plugin.identity)
                .unwrap()
                .ready_for_capture()),
            "oxitone.eq" => assert!(plugin.monitor.curve.is_some()),
            "oxitone.tape" | "oxitone.wavetable" => {}
            _ => panic!("unexpected device {id}"),
        }
        seen.push(id);
    }
    seen.sort_unstable();
    assert_eq!(
        seen,
        [
            "oxitone.eq",
            "oxitone.spectrum",
            "oxitone.tape",
            "oxitone.wavetable"
        ]
    );
    eprintln!(
        "Panel stack verified · 4 visible · {:?}",
        active.read(cx).target
    );
}

/// A compact analyzer has no header meter to invalidate it. Pausing must
/// still repaint the status, then leave the captured data alone until resume.
pub(super) async fn pause_and_resume(
    view: &Entity<Preview>,
    display: &mut super::Display<'_>,
    cx: &mut AsyncApp,
) {
    let (analyzer, eq) = cx.update(|cx| {
        let find = |device| {
            view.read(cx)
                .plugin_windows
                .values()
                .find(|p| p.read(cx).device == device)
                .unwrap()
                .clone()
        };
        use crate::plugin::appearance::Device;
        (find(Device::Monitor), find(Device::Tone))
    });
    // The channel output FFT is requested on the first poll after resume.
    // The insert tap can already have a partial window at that point.
    let eq_ready = |cx: &App| {
        eq.read(cx)
            .monitor
            .curve
            .as_ref()
            .is_some_and(|curve| curve.iter().any(|(_, y)| *y < 1.))
    };
    let read_tick = |cx: &App| {
        view.read(cx)
            .visualizers
            .tick(&analyzer.read(cx).identity)
            .unwrap()
    };
    for playing in [false, true] {
        let before = cx.update(|cx| {
            analyzer.read(cx).parameter_bounds.borrow_mut().clear();
            view.update(cx, |state, cx| {
                assert_ne!(state.playback.playing, playing);
                state.toggle_playback();
                cx.notify();
            });
            read_tick(cx)
        });
        for _ in 0..40 {
            display.wait(cx, 35).await;
            let ready = cx.update(|cx| {
                view.read(cx).playback.playing == playing
                    && !analyzer.read(cx).parameter_bounds.borrow().is_empty()
                    && (!playing || (read_tick(cx) != before && eq_ready(cx)))
            });
            if ready {
                break;
            }
        }
        let tick = cx.update(|cx| {
            assert_eq!(view.read(cx).playback.playing, playing);
            assert!(!analyzer.read(cx).parameter_bounds.borrow().is_empty());
            read_tick(cx)
        });
        if playing {
            assert_ne!(before, tick);
            cx.update(|cx| assert!(eq_ready(cx), "no channel output spectrum after resume"));
        } else {
            display.wait(cx, 180).await;
            cx.update(|cx| assert_eq!(read_tick(cx), tick));
        }
    }
    eprintln!("Panel stack transport verified");
}
