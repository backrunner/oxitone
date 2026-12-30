//! Check measured positions after the actual native window has settled.
use crate::workspace::windows::manager::{WindowId, WindowManager};
use crate::{
    app::preview::Preview,
    plugin::{details::DetailTarget, panel::window::PluginWindow},
};
use gpui::*;

pub(super) fn set_size(windows: &mut WindowManager, id: WindowId) {
    if let Ok(size) = std::env::var("OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE") {
        let (w, h) = size.split_once('x').unwrap();
        let mut bounds = windows.state(id).bounds;
        bounds.width = w.parse().unwrap();
        bounds.height = h.parse().unwrap();
        windows.set_bounds(id, bounds);
    }
}

pub(super) fn open(
    view: &Entity<Preview>,
    mode: &str,
    cx: &mut App,
) -> Option<Entity<PluginWindow>> {
    view.update(cx, |s, cx| {
        let project = s.project.as_ref().unwrap();
        let channel = &project.snapshot.channels[0];
        let target = if mode == "instrument" || mode == "synth" || mode == "graph-instrument" {
            DetailTarget::Instrument(channel.id.clone())
        } else {
            DetailTarget::ChannelInsert(channel.id.clone(), 0)
        };
        let panel = s.open_plugin(target, cx).unwrap();
        if let Ok(page) = std::env::var("OXITONE_PREVIEW_CAPTURE_PAGE") {
            panel.update(cx, |view, cx| {
                assert!(view
                    .panel
                    .as_ref()
                    .unwrap()
                    .pages
                    .iter()
                    .any(|p| p.id == page));
                view.page = page;
                cx.notify();
            });
        }
        let id = WindowId::Plugin(panel.entity_id().as_u64());
        set_size(&mut s.document.windows, id);
        let mut bounds = s.document.windows.state(id).bounds;
        if s.document.windows.desktop.get().size.width >= px(1200.) {
            bounds.x = 80.;
            bounds.y = 22.;
        }
        s.document.windows.set_bounds(id, bounds);
        cx.notify();
        Some(panel)
    })
}

pub(super) fn verify(entity: &Entity<PluginWindow>, cx: &App) {
    let panel = entity.read(cx);
    let preview = panel.owner.upgrade().unwrap();
    let windows = &preview.read(cx).document.windows;
    let frame = windows.bounds(WindowId::Plugin(entity.entity_id().as_u64()));
    let origin = windows.desktop.get().origin;
    eprintln!(
        "Panel frame · {} {} {} {} pt",
        f32::from(origin.x) + frame.x,
        f32::from(origin.y) + frame.y,
        frame.width,
        frame.height
    );
    eprintln!(
        "Panel scroll range {} pt",
        f32::from(panel.scroll.max_offset().y)
    );
    let descriptor = &panel.details.as_ref().unwrap().info.descriptor;
    let slot = match descriptor.plugin_id.as_str() {
        "oxitone.sampler" => Some("sample"),
        "oxitone.slicer" => Some("state.sampleId"),
        "oxitone.convolver" => Some("impulse"),
        _ => None,
    };
    if let Some(slot) = slot {
        let area = panel.sample_slots.borrow()[slot];
        if slot == "impulse" {
            assert!(
                area.size.height > px(55.) && area.size.width > px(300.),
                "expected a full impulse strip, got {area:?}"
            );
        } else {
            let bounds = panel.parameter_bounds.borrow();
            let key = if slot == "sample" {
                "graph-area:graph:start:"
            } else {
                "graph-area:"
            };
            let chart = bounds[key];
            assert!(
                area.size.height >= px(24.) && area.size.width > px(300.),
                "source slot clipped: {area:?}"
            );
            assert!(
                chart.size.height >= px(80.) && chart.size.width > px(300.),
                "source timeline clipped: {chart:?}"
            );
            let waveform = panel.plots[0]
                .waveform
                .as_ref()
                .expect("expected prepared waveform on main timeline");
            assert!(waveform.peaks.iter().any(|p| p.1 > 0.2));
            eprintln!(
                "Prepared sample timeline verified · {} × {} pt",
                f32::from(chart.size.width),
                f32::from(chart.size.height)
            );
        }
        assert!(
            panel.project.sample_waveforms.values().any(|w| {
                w.frames == 48000 && w.sample_rate == 48000 && w.peaks.iter().any(|p| p.1 > 0.2)
            }),
            "missing prepared test waveform"
        );
        eprintln!("Prepared sample strip verified");
    }
    if !panel.single_page() {
        return;
    }
    let source = panel.source_button.get();
    assert!(source.size.width > px(0.), "missing source button");
    if let Some(bypass) = panel.parameter_bounds.borrow().get("host:bypass") {
        assert!(
            (bypass.center().y - source.center().y).abs() < px(4.),
            "host controls and source action should share a row: {bypass:?} {source:?}"
        );
    }
}
