//! The destination is the base name. The last export reveals its actual path,
//! including any sequence number chosen while another render was in flight.
use super::{controls::field_label, state::ExportUi};
use crate::{
    app::preview::Preview,
    ui::{controls::tip, icons::Icon, tokens::font},
};
use gpui::{prelude::*, *};
use std::path::PathBuf;

fn saved_path(exp: &ExportUi) -> Option<PathBuf> {
    let report = exp.report.as_ref()?;
    let master = report.files.iter().find(|file| file.stem.is_none())?;
    let mut path = PathBuf::from(&master.path);
    if report.files.len() > 1 || exp.stems != oxitone_render::StemMode::None {
        path.pop();
    }
    Some(path)
}

pub(super) fn view(this: &Preview, cx: &Context<Preview>) -> Div {
    let exp = &this.document.export;
    let t = this.theme;
    let path_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Destination"))
        .child(super::path_editor::field(this, cx))
        .child(
            t.button("export-choose", "Choose…")
                .on_click(cx.listener(|this, _, _, cx| this.choose_export_path(cx))),
        );

    let mut status = div()
        .h(px(23.))
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(font::SMALL))
        .text_color(rgb(t.muted));
    if let Some(path) = saved_path(exp) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let hint = path.display().to_string();
        status = status
            .child(
                div()
                    .id("saved-export-path")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(t.accent))
                    .tooltip(move |_, cx| tip(t, hint.clone(), cx))
                    .child(format!("Saved {name}")),
            )
            .child(
                t.icon_button("reveal-export", Icon::Folder, "Reveal export in Finder")
                    .on_click(move |_, _, cx| cx.reveal_path(&path)),
            );
    } else if !exp.running {
        status = status.child(if exp.replace_target.is_some() {
            "Replace the file chosen in the save dialog."
        } else {
            "Existing files are kept. New takes get a number."
        });
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(path_row)
        .child(status)
}
