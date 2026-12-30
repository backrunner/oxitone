//! Staged generator output bin supporting one-click commit and SampleDrag onto Arrangement.
mod commit;
use crate::{
    app::preview::Preview,
    browser::sample_drop::{SampleDrag, SampleSource},
    document::wire::DocumentOperation,
    generator::wire::{GeneratorArtifact, GeneratorCommand},
    ui::controls::tip,
    ui::icons::Icon,
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    let takes = items(this);

    let mut header = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1()
        .child(t.overline("Take Bin"))
        .child(t.label(takes.len().to_string()))
        .child(div().flex_1());
    for (mode, label) in [
        ("stretch", "Stretch"),
        ("repitch", "Repitch"),
        ("off", "Original"),
    ] {
        let m = mode.to_owned();
        header = header.child(
            t.tool(format!("gen-fit-{mode}"), label, ui.fit_mode == mode)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.document.generators.fit_mode = m.clone();
                    cx.notify();
                })),
        );
    }
    if takes.iter().any(|item| {
        matches!(
            item,
            GeneratorArtifact::AudioStems {
                source_clip: Some(_),
                ..
            }
        )
    }) {
        header = header.child(
            t.tool("gen-mute-src", "Mute source", ui.mute_source_clip)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.document.generators.mute_source_clip =
                        !this.document.generators.mute_source_clip;
                    cx.notify();
                })),
        );
    }
    let body = super::activity::list(
        "generator-takes",
        takes.len(),
        ROW_HEIGHT,
        &ui.take_scroll,
        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
            let takes = items(this);
            range
                .filter_map(|i| takes.iter().rev().nth(i))
                .map(|item| row(this, item, cx))
                .collect()
        }),
    );
    div().flex().flex_col().gap_2().child(header).child(body)
}

fn items(this: &Preview) -> &[GeneratorArtifact] {
    this.document
        .view
        .as_ref()
        .map_or(&[][..], |v| v.generator_takes.as_slice())
}

const ROW_HEIGHT: f32 = 52.;
fn row(this: &Preview, artifact: &GeneratorArtifact, cx: &Context<Preview>) -> Div {
    let t = this.theme;

    let (id, title, detail, place_label, drag_source) = match artifact {
        GeneratorArtifact::AudioTake {
            id,
            generator_name,
            label,
            path,
            start_beat,
            duration_beats,
            ..
        } => (
            id.clone(),
            label.clone(),
            format!("{generator_name} · {duration_beats:.2}b @ {start_beat:.1} · drag or Place"),
            "Place",
            Some((path.clone(), label.clone())),
        ),
        GeneratorArtifact::AudioStems {
            id,
            generator_name,
            label,
            stems,
            start_beat,
            duration_beats,
            ..
        } => (
            id.clone(),
            format!("{label} ({} stems)", stems.len()),
            format!("{generator_name} · {duration_beats:.2}b @ {start_beat:.1}"),
            "Split to Tracks",
            None,
        ),
        GeneratorArtifact::Pattern {
            id,
            generator_name,
            label,
            notes,
            start_beat,
            length_beats,
            ..
        } => (
            id.clone(),
            label.clone(),
            format!(
                "{generator_name} · {} notes · {length_beats:.2}b @ {start_beat:.1}",
                notes.len()
            ),
            "Place Pattern",
            None,
        ),
    };
    let commit_id = id.clone();
    let discard_id = id.clone();
    let mut info = div()
        .flex_1()
        .min_w_0()
        .id(SharedString::from(format!("gen-take-drag-{id}")))
        .child(div().text_size(px(font::BODY)).truncate().child(title))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .truncate()
                .child(detail),
        );
    if let GeneratorArtifact::AudioStems { stems, .. } = artifact {
        let names = stems
            .iter()
            .map(|stem| stem.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        info = info.tooltip(move |_, cx| tip(t, names.clone(), cx));
    }
    if let Some((path, label)) = drag_source {
        info = info.cursor_grab().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if this.document_ready() {
                    this.document.browser.drag = Some(SampleDrag::new(
                        SampleSource::File { path: path.clone() },
                        label.clone(),
                        event.position,
                    ));
                    cx.notify();
                }
            }),
        );
    }
    let row = div()
        .id(SharedString::from(format!("gen-take-{id}")))
        .w_full()
        .h(px(46.))
        .px_2()
        .rounded(px(radius::SM))
        .bg(rgb(t.bg))
        .border_1()
        .border_color(rgb(t.border))
        .flex()
        .items_center()
        .gap_2()
        .child(info)
        .child(
            t.button(format!("gen-place-{id}"), place_label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.commit_generator_artifact(&commit_id);
                    cx.notify();
                })),
        )
        .child(
            t.icon_button(format!("gen-discard-{id}"), Icon::Close, "Discard take")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.document_request(DocumentOperation::Generator {
                        command: GeneratorCommand::Discard {
                            artifact_id: discard_id.clone(),
                        },
                    });
                    cx.notify();
                })),
        );

    div()
        .w_full()
        .h(px(ROW_HEIGHT))
        .pr_2()
        .relative()
        .children(super::form::marker(this, || format!("take:{id}")))
        .child(row)
}
