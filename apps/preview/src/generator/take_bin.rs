//! Staged generator output bin supporting one-click commit and SampleDrag onto Arrangement.
use crate::{
    app::preview::Preview,
    browser::sample_drop::{SampleDrag, SampleSource},
    document::wire::DocumentOperation,
    generator::wire::{GeneratorArtifact, GeneratorCommand, GeneratorJobView},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    let takes = this
        .document
        .view
        .as_ref()
        .map_or(&[][..], |v| v.generator_takes.as_slice());

    let mut header = div()
        .flex()
        .items_center()
        .gap_1()
        .child(t.overline("Take Bin"))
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
    header = header.child(
        t.tool("gen-mute-src", "Mute src", ui.mute_source_clip)
            .on_click(cx.listener(|this, _, _, cx| {
                this.document.generators.mute_source_clip =
                    !this.document.generators.mute_source_clip;
                cx.notify();
            })),
    );

    let mut root = div().flex().flex_col().gap_2().child(header);
    if takes.is_empty() {
        return root.child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(
                    "Generated takes, stem groups, and patterns will appear here for placement.",
                ),
        );
    }

    for artifact in takes.iter().rev() {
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
                format!(
                    "{generator_name} · {duration_beats:.2}b @ {start_beat:.1} · drag or Place"
                ),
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
                format!(
                    "{generator_name} · {} · {duration_beats:.2}b @ {start_beat:.1}",
                    stems
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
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
        let commit_item = artifact.clone();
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
            .px_2()
            .py_1()
            .rounded(px(radius::SM))
            .bg(rgb(t.bg))
            .border_1()
            .border_color(rgb(t.border))
            .flex()
            .items_center()
            .gap_2()
            .child(info)
            .child(
                t.primary(format!("gen-place-{id}"), place_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_generator_artifact(&commit_item);
                        cx.notify();
                    })),
            )
            .child(
                t.ghost(format!("gen-discard-{id}"), "×")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.document_request(DocumentOperation::Generator {
                            command: GeneratorCommand::Discard {
                                artifact_id: discard_id.clone(),
                            },
                        });
                        cx.notify();
                    })),
            );
        root = root.child(row);
    }
    root
}

pub fn jobs_view(this: &Preview, jobs: &[GeneratorJobView], cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let mut list = div().flex().flex_col().gap_1();
    for job in jobs.iter().rev().take(4) {
        let mut row = div()
            .px_2()
            .py_1()
            .rounded(px(radius::SM))
            .bg(rgb(t.bg))
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(font::SMALL))
            .child(div().flex_1().truncate().child(format!(
                "{} · {} ({})",
                job.generator_name,
                job.action_id,
                job.error
                    .as_ref()
                    .map_or(job.progress.as_deref().unwrap_or(&job.status), |e| &e.message)
            )));
        if job.status == "running" {
            let id = job.id.clone();
            row = row.child(
                t.ghost(format!("gen-cancel-{}", job.id), "Cancel")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cancel_generator_job(id.clone());
                        cx.notify();
                    })),
            );
        }
        list = list.child(row);
    }
    list
}

impl Preview {
    pub fn commit_generator_artifact(&mut self, artifact: &GeneratorArtifact) {
        let fallback_track = self.effective_target_track();
        let ui = &self.document.generators;
        let (id, start_beat, duration_beats, track) = match artifact {
            GeneratorArtifact::AudioTake {
                id,
                start_beat,
                duration_beats,
                track,
                ..
            } => (
                id.clone(),
                *start_beat,
                Some(*duration_beats),
                track.or(fallback_track),
            ),
            GeneratorArtifact::AudioStems {
                id,
                start_beat,
                duration_beats,
                ..
            } => (id.clone(), *start_beat, Some(*duration_beats), None),
            GeneratorArtifact::Pattern {
                id,
                start_beat,
                duration_beats,
                track,
                ..
            } => (
                id.clone(),
                *start_beat,
                Some(*duration_beats),
                track.or(fallback_track),
            ),
        };
        self.document_request(DocumentOperation::Generator {
            command: GeneratorCommand::Commit {
                artifact_id: id,
                track,
                start_beat,
                duration_beats,
                fit_mode: ui.fit_mode.clone(),
                mute_source_clip: matches!(artifact, GeneratorArtifact::AudioStems { .. })
                    .then_some(ui.mute_source_clip),
            },
        });
    }
}
