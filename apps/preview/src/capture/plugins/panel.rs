//! Check measured positions after the actual native window has settled.
use crate::plugin::panel::window::PluginWindow;
use gpui::*;

pub(super) fn verify(panel: &PluginWindow) {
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
