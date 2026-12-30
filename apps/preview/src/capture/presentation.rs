//! Opt-in framing of the real workspace. Playback goes through the simulated sink.
use crate::{app::preview::Preview, plugin::details::DetailTarget, workspace::layout::DockMode};
use gpui::*;
use oxitone_core::wire::ProjectSnapshot;

pub fn window_size() -> Size<Pixels> {
    let default = size(px(1440.), px(920.));
    if std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_none() {
        return default;
    }
    let Ok(value) = std::env::var("OXITONE_PREVIEW_CAPTURE_SIZE") else {
        return default;
    };
    let (w, h) = value
        .split_once('x')
        .expect("capture size must be WIDTHxHEIGHT");
    let w = w
        .parse::<u16>()
        .expect("invalid capture width")
        .clamp(1060, 3840);
    let h = h
        .parse::<u16>()
        .expect("invalid capture height")
        .clamp(720, 2160);
    size(px(f32::from(w)), px(f32::from(h)))
}

pub(super) fn ready_revision(view: &Preview, wait_for_save: bool) -> Option<u64> {
    let projected = view.project.as_ref()?.snapshot.revision;
    if wait_for_save {
        let doc = view.document.view.as_ref()?;
        if !view.document_ready() || doc.modified || doc.saved_revision != doc.revision as i64 {
            return None;
        }
    }
    Some(projected)
}

fn plugin_id(device: &str) -> String {
    if device.contains('.') {
        device.to_owned()
    } else {
        format!("oxitone.{device}")
    }
}

fn device_on(song: &ProjectSnapshot, id: &str, plugin: &str) -> Option<DetailTarget> {
    if let Some(channel) = song.channels.iter().find(|c| c.id == id) {
        if channel.instrument.plugin_id == plugin {
            return Some(DetailTarget::Instrument(id.to_owned()));
        }
        let index = channel
            .effect_chain
            .iter()
            .position(|fx| fx.plugin_id == plugin)?;
        return Some(DetailTarget::ChannelInsert(id.to_owned(), index));
    }
    let bus = song.mixer_channels.iter().find(|b| b.id == id)?;
    let index = bus.inserts.iter().position(|fx| fx.plugin_id == plugin)?;
    Some(DetailTarget::BusInsert(id.to_owned(), index))
}

fn performance(view: &mut Preview, cx: &mut Context<Preview>, start: f64) {
    let project = view.project.as_ref().unwrap();
    // Short examples end before the usual cue. Stay inside their music.
    let end = project.plan.content_end_beat.to_f64();
    let start = if start < end { start } else { end * 0.25 };
    let position = crate::transport::playback::frame(project, start);
    open_device(view, cx);
    view.play_from(position);
    super::tape_frames::begin();
    cx.notify();
}

pub(crate) fn open_device(view: &mut Preview, cx: &mut Context<Preview>) {
    let project = view.project.as_ref().unwrap();
    if let Ok(device) = std::env::var("OXITONE_PREVIEW_CAPTURE_DEVICE") {
        let plugin = plugin_id(&device);
        let target = view
            .ordered_strips()
            .into_iter()
            .find_map(|strip| {
                let target = device_on(&project.snapshot, &strip.id, &plugin)?;
                eprintln!("Performance device {plugin} on {}", strip.name);
                Some(target)
            })
            .expect("Capture device is missing from the song");
        view.select_mixer(target.owner());
        view.open_plugin(target, cx)
            .expect("Capture device needs a valid panel");
    }
    cx.notify();
}

pub fn verify(view: &Preview, cx: &App) {
    super::tape_frames::finish(cx);
    if std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").as_deref() == Ok("performance") {
        assert!(
            view.playback.playing && view.playback.audible > view.cue_frame,
            "simulated playback did not advance"
        );
        let device = std::env::var("OXITONE_PREVIEW_CAPTURE_DEVICE").unwrap_or_default();
        let plugin = plugin_id(&device);
        if crate::visualizer::is_visualizer(&plugin) {
            let panel = view
                .plugin_windows
                .values()
                .map(|p| p.read(cx))
                .find(|p| {
                    p.details
                        .as_ref()
                        .is_some_and(|d| d.info.descriptor.plugin_id == plugin)
                })
                .expect("analyzer panel");
            assert!(
                view.visualizers
                    .state(&panel.identity)
                    .is_some_and(|s| s.ready_for_capture()),
                "expected live signal on the selected analyzer"
            );
            eprintln!(
                "Live analyzer signal verified on {} insert {}",
                panel.target.owner(),
                panel.target.slot().unwrap() + 1
            );
        }
        if device == "eq" {
            let eq = view
                .plugin_windows
                .values()
                .map(|p| p.read(cx))
                .find(|p| p.output_available())
                .expect("live equalizer");
            let curve = eq.monitor.curve.as_ref().expect("channel spectrum");
            let visible = curve.iter().filter(|(_, y)| *y < 1.).count();
            assert!(visible > 0, "simulated channel output should contain audio");
            eprintln!(
                "Channel spectrum verified · {visible} visible points on {}",
                eq.target.owner()
            );
        }
        eprintln!(
            "Performance capture advanced to frame {} xruns={} faults={} load={:.1}% diagnostic={}",
            view.playback.audible,
            view.playback.xruns,
            view.playback.faults,
            view.playback.load * 100.,
            view.active_diagnostic().map_or("none", |d| d.code.as_str())
        );
    }
}

pub(super) fn prepare_gestures(view: &mut Preview, cx: &mut Context<Preview>) {
    assert!(view.workspace.dock_open && !view.document.patterns_open);
    assert_eq!(view.workspace.dock, DockMode::Split);
    assert!(!view.document.browser_open && !view.document.windows.piano_open);
    eprintln!("Default workspace verified: arrangement, piano and mixer");
    // Legacy gesture scenarios exercise a full-width docked piano.
    view.workspace.dock = DockMode::Piano;
    cx.notify();
}

pub fn prepare(view: &mut Preview, cx: &mut Context<Preview>, start: f64) {
    let layout = std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").unwrap_or_default();
    if layout == "performance" {
        return performance(view, cx, start);
    }
    if layout == "library" || layout == "palette" {
        view.document.manager.open = layout == "library";
        view.palette.open = layout == "palette";
        view.palette.query = std::env::var("OXITONE_PREVIEW_CAPTURE_QUERY").unwrap_or_default();
        cx.notify();
        return;
    }
    if layout == "status" {
        view.status_details = true;
        cx.notify();
        return;
    }
    if layout != "readme" && layout != "code" {
        return;
    }
    // `code` frames the README workspace with the code editor docked beside it.
    view.document.show_code = layout == "code";
    let pattern = view.project.as_ref().and_then(|project| {
        crate::pattern::navigation::patterns(project)
            .get(1)
            .map(|pattern| pattern.id.clone())
    });
    if let Some(pattern) = pattern {
        view.select_pattern(&pattern);
    }
    view.document.patterns_open = false;
    view.workspace.dock_open = true;
    view.workspace.dock = DockMode::Split;
    view.workspace.editor_height = 430.;
    cx.notify();
}

#[cfg(test)]
#[path = "../../tests/unit/capture/presentation.rs"]
mod tests;
