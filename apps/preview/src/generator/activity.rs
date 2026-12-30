//! Bound both generator result lists to their visible rows. Active jobs stay
//! reachable, even when many subsequent jobs have already finished.
use super::{form::marker, wire::GeneratorJobView};
use crate::{
    app::preview::Preview,
    ui::{
        controls::tip,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};
use gpui_component::scroll::{Scrollbar, ScrollbarMode};
use std::ops::Range;

pub(super) fn list(
    id: &'static str,
    count: usize,
    height: f32,
    scroll: &UniformListScrollHandle,
    render: impl 'static + Fn(Range<usize>, &mut Window, &mut App) -> Vec<Div>,
) -> impl IntoElement {
    let rows = uniform_list(id, count, render)
        .track_scroll(scroll)
        .w_full()
        .h(px(count.min(4) as f32 * height));
    div()
        .id((id, 0usize))
        .relative()
        .child(rows)
        .when(count > 4, |d| {
            d.child(Scrollbar::vertical(scroll).mode(ScrollbarMode::Always))
        })
}

fn jobs(this: &Preview) -> &[GeneratorJobView] {
    this.document
        .view
        .as_ref()
        .map_or(&[][..], |doc| doc.generator_jobs.as_slice())
}

pub(super) fn running(this: &Preview) -> usize {
    jobs(this)
        .iter()
        .filter(|job| job.status == "running")
        .count()
}

fn ordered(jobs: &[GeneratorJobView]) -> impl Iterator<Item = &GeneratorJobView> {
    let latest = jobs.iter().rev();
    latest
        .clone()
        .filter(|j| j.status == "running")
        .chain(latest.filter(|j| j.status != "running"))
}

const HEIGHT: f32 = 36.;
pub(super) fn view(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let count = jobs(this).len();
    let rows = list(
        "generator-jobs",
        count,
        HEIGHT,
        &this.document.generators.job_scroll,
        cx.processor(|this, range: Range<usize>, _, cx| {
            ordered(jobs(this))
                .skip(range.start)
                .take(range.len())
                .map(|j| row(this, j, cx))
                .collect()
        }),
    );
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(t.overline("Jobs"))
                .child(t.label(count.to_string())),
        )
        .child(rows)
}

fn row(this: &Preview, job: &GeneratorJobView, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let message = job
        .error
        .as_ref()
        .map_or(job.progress.as_deref().unwrap_or(&job.status), |e| {
            &e.message
        });
    let color = if job.error.is_some() {
        t.danger
    } else if job.status == "running" {
        t.accent
    } else {
        t.muted
    };
    let action = this
        .document
        .view
        .as_ref()
        .and_then(|d| d.generators.iter().find(|g| g.handle == job.generator))
        .and_then(|g| g.actions.iter().find(|a| a.id == job.action_id))
        .map_or(job.action_id.as_str(), |a| a.title.as_str());
    let title = format!("{} · {action}", job.generator_name);
    let range = format!("Beat {} · {} beats", job.start_beat, job.duration_beats);
    let info = format!("{title}\n{range}\n{message}");
    let wide = this
        .document
        .windows
        .bounds(crate::workspace::windows::manager::WindowId::Generators)
        .width
        >= 604.;
    let mut row = div()
        .h(px(32.))
        .rounded(px(radius::SM))
        .bg(rgb(t.bg))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(font::SMALL))
        .child(
            div()
                .id(SharedString::from(format!("gen-status-{}", job.id)))
                .min_w_0()
                .flex_1()
                .truncate()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().truncate().child(title))
                .when(wide, |d| {
                    d.child(
                        div()
                            .max_w(px(155.))
                            .truncate()
                            .text_color(rgb(t.muted))
                            .child(range),
                    )
                })
                .child(
                    div()
                        .max_w(relative(0.38))
                        .truncate()
                        .text_color(rgb(color))
                        .child(message.to_owned()),
                )
                .tooltip(move |_, cx| tip(t, info.clone(), cx)),
        );
    if job.status == "running" {
        let id = job.id.clone();
        row = row.child(
            t.button(format!("gen-cancel-{id}"), "Cancel")
                .relative()
                .children(marker(this, || format!("cancel:{}", job.id)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cancel_generator_job(id.clone());
                    cx.notify();
                })),
        );
    }
    div().w_full().h(px(HEIGHT)).pr_2().child(row)
}

pub(super) fn jump(this: &Preview, n: usize, cx: &Context<Preview>) -> impl IntoElement {
    this.theme
        .tool("gen-show-running", format!("{n} running"), true)
        .relative()
        .children(marker(this, || "jobs".into()))
        .on_click(cx.listener(|this, _, _, cx| {
            let ui = &this.document.generators;
            ui.scroll.set_offset(Point::default());
            ui.job_scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        }))
}
