//! Non-blocking ghost placeholder drawn on Arrangement tracks during active generator jobs.
use crate::{
    app::preview::{alpha, Preview},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, track_index: usize, zoom: f32) -> Option<Div> {
    let jobs = this.document.view.as_ref().map(|v| &v.generator_jobs)?;
    let matching: Vec<_> = jobs
        .iter()
        .filter(|job| job.status == "running" && job.track.unwrap_or(0) == track_index)
        .collect();
    if matching.is_empty() {
        return None;
    }
    let mut layer = div().absolute().inset_0();
    let t = this.theme;
    for job in matching {
        let left = job.start_beat as f32 * zoom;
        let width = (job.duration_beats as f32 * zoom).max(24.);
        layer = layer.child(
            div()
                .absolute()
                .left(px(left))
                .top(px(4.))
                .w(px(width))
                .h(px(crate::playlist::lane::ROW - 10.))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(radius::SM))
                .bg(alpha(t.accent, 0.14))
                .border_1()
                .border_color(alpha(t.accent, 0.75))
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.accent))
                .truncate()
                .child(format!(
                    "Generating · {} ({})",
                    job.generator_name,
                    job.progress.as_deref().unwrap_or("working")
                )),
        );
    }
    Some(layer)
}
