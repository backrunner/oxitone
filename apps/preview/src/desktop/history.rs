//! The system owns recent documents. Render only the durable paths it provides.
use super::{home::COMMANDS, project_name, Action, Desktop};
use crate::{
    app::preview::{alpha, Preview},
    ui::{
        controls::tip,
        icons::{icon, Icon},
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

pub(super) fn view(t: Theme, desktop: &Desktop, cx: &Context<Preview>) -> Div {
    let mut list = div()
        .w_full()
        .mt_2()
        .pt_2()
        .border_t_1()
        .border_color(rgb(t.border))
        .flex()
        .flex_col();
    if desktop.recent.is_empty() {
        return list.child(
            div()
                .id("drop-or-choose")
                .w_full()
                .h(px(128.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .cursor_pointer()
                .rounded(px(radius::LG))
                .hover(move |d| d.bg(rgb(t.panel)))
                .on_click(cx.listener(|this, _, _, cx| this.choose_project(Action::Open, cx)))
                .child(pages(t))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Drop a project anywhere to open it"),
                )
                .child(
                    div()
                        .text_size(px(font::BODY))
                        .text_color(rgb(t.muted))
                        .child("Your recent projects will appear here."),
                ),
        );
    }
    list = list.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pb_1()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Recent projects"),
            )
            .child(
                div()
                    .text_color(rgb(t.muted))
                    .text_size(px(font::SMALL))
                    .child("Or drop a project to open it"),
            ),
    );
    for (index, path) in desktop.recent.iter().cloned().enumerate() {
        let kind = match path.extension() {
            Some(ext) if ext.eq_ignore_ascii_case("oxi") => Icon::Arrange,
            Some(ext) if ext == "ts" || ext == "mts" => Icon::Code,
            _ => Icon::Folder,
        };
        let selected = desktop.selection == Some(COMMANDS.len() + index);
        let full = path.to_string_lossy().into_owned();
        let parent = path.parent().unwrap_or(&path);
        let folder = std::env::home_dir()
            .and_then(|home| parent.strip_prefix(home).ok())
            .map_or_else(
                || parent.to_path_buf(),
                |dir| std::path::Path::new("~").join(dir),
            );
        list = list.child(
            div()
                .id(("recent", index))
                .flex()
                .items_center()
                .gap_2()
                .h(px(42.))
                .px_2()
                .rounded(px(radius::SM))
                .cursor_pointer()
                .hover(move |d| d.bg(rgb(t.panel)))
                .when(selected, |d| d.bg(rgb(t.selected)))
                .child(icon(kind, t.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(project_name(&path)),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(font::SMALL))
                                .text_color(rgb(t.muted))
                                .child(folder.to_string_lossy().into_owned()),
                        ),
                )
                .child(icon(Icon::Right, t.faint))
                .tooltip(move |_, cx| tip(t, full.clone(), cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(d) = &mut this.desktop {
                        d.select(Action::Open, path.clone());
                    }
                    cx.notify();
                })),
        );
    }
    list
}

fn pages(t: Theme) -> Div {
    let sheet = |x, y, color, symbol| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(35.))
            .h(px(40.))
            .rounded(px(5.))
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(t.panel))
            .border_1()
            .border_color(alpha(color, 0.55))
            .child(icon(symbol, color))
    };
    div()
        .relative()
        .w(px(57.))
        .h(px(52.))
        .mb_1()
        .child(sheet(1., 0., t.secondary, Icon::Code))
        .child(sheet(20., 11., t.accent, Icon::Wave))
}
