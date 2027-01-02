//! Generator plugin frame. Keep the action and time range in view while
//! scrolling the schema. On short screens every region can scroll together.
use super::{
    activity, fields,
    form::{self, input_chip},
    header,
    state::GeneratorInputTarget,
    take_bin,
};
use crate::{app::preview::Preview, ui::tokens::font, workspace::windows::manager::WindowId};
use gpui::{prelude::*, *};

fn empty(this: &Preview, cx: &Context<Preview>) -> Div {
    use crate::ui::sketch::{draw, Sketch};
    let t = this.theme;
    let height = this.document.windows.bounds(WindowId::Generators).height;
    let art = draw(t, Sketch::Stems);
    let actions = div()
        .flex()
        .justify_center()
        .flex_wrap()
        .gap_2()
        .mt_2()
        .child(
            t.primary("gen-connect-empty", "Connect MCP")
                .relative()
                .children(form::marker(this, || "connect".into()))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.document.generators.adding_mcp = true;
                    this.document.generators.scroll.set_offset(Point::default());
                    cx.notify();
                })),
        )
        .child(
            t.ghost("gen-suno-empty", "Suno MCP preset")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.prefill_suno_mcp();
                    cx.notify();
                })),
        );
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .min_h(px((height - 92.).max(0.)))
        .gap_2()
        .py_3()
        .px_2()
        .child(div().mb_3().child(art))
        .child(t.dialog_title("Connect a generator"))
        .child(
            div()
                .max_w(px(344.))
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .text_center()
                .child("Add an MCP server or install a generator package to create audio, stems or patterns."),
        )
        .child(actions)
}

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> AnyElement {
    let t = this.theme;
    let ui = &this.document.generators;
    if let Some(areas) = &ui.areas {
        areas.borrow_mut().clear();
    }
    let doc = this.document.view.as_ref();
    let entries = doc.map_or(&[][..], |v| v.generators.as_slice());
    let selected = this.active_generator();
    let action = selected.and_then(|g| this.active_generator_action(g));
    let bounds = this.document.windows.bounds(WindowId::Generators);
    let narrow = bounds.width < 604.;
    let pinned = bounds.height >= if narrow { 510. } else { 360. }
        && entries.len() <= 3
        && selected.is_none_or(|g| g.actions.len() <= 4);
    let top = (ui.adding_mcp || !entries.is_empty())
        .then(|| header::view(this, entries, selected, narrow, cx));
    let mut panel = div()
        .size_full()
        .flex()
        .flex_col()
        .min_h_0()
        .min_w_0()
        .bg(rgb(t.panel))
        .capture_key_down(cx.listener(Preview::cancel_generator_field));
    let mut scroll = div()
        .id("generators-scroll")
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .track_scroll(&ui.scroll);
    if pinned {
        panel = panel.children(top);
    } else {
        scroll = scroll.children(top);
    }
    let mut content = div().flex().flex_col().p_3().gap_3().flex_shrink_0();
    let error = ui.error.as_ref().or_else(|| {
        selected
            .filter(|g| g.status == "invalid" && !ui.adding_mcp)
            .and_then(|g| g.diagnostic.as_ref())
    });
    if let Some(error) = error {
        content = content.child(
            div()
                .px_2()
                .py_1()
                .border_l_2()
                .border_color(rgb(t.danger))
                .text_size(px(font::SMALL))
                .text_color(rgb(t.danger))
                .child(error.clone()),
        );
    }
    let active = activity::running(this) > 0;
    if active {
        content = content.child(activity::view(this, cx));
    }
    let mut footer = None;
    if ui.adding_mcp {
        content = content.child(form::connection(this, cx));
    } else if let Some(entry) = selected {
        if let Some(act) = action {
            content = content.child(fields::view(this, &entry.handle, act, bounds.width, cx));
            footer = Some(context_bar(
                this,
                act.accepts_reference_audio.unwrap_or(false),
                &act.kind,
                cx,
            ));
        } else if error.is_none() {
            content = content
                .child(t.label("No actions are available. Inspect the server to load its tools."));
        }
    } else {
        content = content.child(empty(this, cx));
    }
    if let Some(doc) = doc {
        if !active && !doc.generator_jobs.is_empty() {
            content = content.child(activity::view(this, cx));
        }
        if !doc.generator_takes.is_empty() {
            content = content.child(take_bin::view(this, cx));
        }
    }
    scroll = scroll.child(content);
    if !pinned {
        scroll = scroll.children(footer.take());
    }
    let body = div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(scroll)
        .child(
            gpui_component::scroll::Scrollbar::vertical(&ui.scroll)
                .mode(gpui_component::scroll::ScrollbarMode::Always)
                .viewport_from_layout(),
        );
    panel
        .child(body)
        .children(footer)
        .children(super::picker::overlay(this, cx))
        .into_any_element()
}

fn context_bar(this: &Preview, has_ref: bool, action_kind: &str, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    // The same section mean the generator receives.
    let beats = |text: &str| text.trim().parse().ok().filter(|v: &f64| v.is_finite());
    let bpm = this.project.as_ref().map_or(120., |p| {
        p.mean_bpm(
            beats(&ui.start_beat).unwrap_or(0.),
            beats(&ui.duration_beats).unwrap_or(0.),
        )
    });
    let mut row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_2()
        .border_t_1()
        .border_color(rgb(t.border))
        .flex_shrink_0()
        .py_2()
        .px_3()
        .child(input_chip(
            this,
            "Start",
            GeneratorInputTarget::StartBeat,
            ui.start_beat.clone(),
            cx,
        ))
        .child(input_chip(
            this,
            "Beats",
            GeneratorInputTarget::DurationBeats,
            ui.duration_beats.clone(),
            cx,
        ))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(format!("{bpm:.1} BPM")),
        )
        .child(super::picker::button(
            this,
            super::picker::Target::Track,
            "",
            cx,
        ));
    let count = this
        .document
        .view
        .as_ref()
        .map_or(0, |doc| doc.generator_takes.len());
    let running = activity::running(this);
    if running > 0 {
        row = row.child(activity::jump(this, running, cx));
    }
    if count > 0 {
        row = row.child(
            t.button("gen-show-takes", format!("Takes · {count}"))
                .relative()
                .children(form::marker(this, || "takes".into()))
                .on_click(cx.listener(|this, _, _, cx| {
                    let ui = &this.document.generators;
                    ui.scroll.scroll_to_bottom();
                    ui.take_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                })),
        );
    }
    if has_ref {
        row = row.child(
            t.tool("gen-ref-toggle", "Reference audio", ui.reference_audio)
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.commit_generator_field() {
                        cx.notify();
                        return;
                    }
                    this.document.generators.reference_audio =
                        !this.document.generators.reference_audio;
                    cx.notify();
                })),
        );
    }
    if action_kind == "transformAudio" {
        let label = this
            .selected_sample_clip_ref()
            .map_or("Select an audio clip".into(), |c| {
                format!("Clip {}", c.clip + 1)
            });
        row = row.child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(label),
        );
    }
    row.child(div().flex_1()).child(
        t.primary(
            "gen-run",
            if action_kind == "transformAudio" {
                "Transform"
            } else {
                "Generate"
            },
        )
        .relative()
        .children(form::marker(this, || "run".into()))
        .on_click(cx.listener(|this, _, _, cx| {
            this.submit_generator_run();
            cx.notify();
        })),
    )
}
