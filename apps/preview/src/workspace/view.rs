//! Compose the desktop, diagnostics and modal layers; state is owned by Preview.
use crate::{app::preview::Preview, ui::island::GUTTER};
use gpui::{prelude::*, *};

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.close.open || self.document.export.open || self.show_shortcuts || self.show_about {
            self.view_menu.selected = None;
            self.pattern_picker.selected = None;
            self.palette.open = false;
            crate::app::pointer_capture::cancel(self);
        }
        let theme = self.theme;
        self.prepare_chain(window, cx);
        // Hit tests only use zones painted in this frame, including virtualized devices.
        self.document.mixer.insert.bounds.borrow_mut().clear();
        let mut root = div()
            .id("preview-workspace")
            .track_focus(&self.workspace_focus)
            .on_action(cx.listener(Self::about_action))
            .on_action(cx.listener(Self::help_action))
            .on_action(cx.listener(Self::quit_action))
            .on_action(cx.listener(Self::new_project_action))
            .on_action(cx.listener(Self::new_folder_action))
            .on_action(cx.listener(Self::new_demo_action))
            .on_action(cx.listener(Self::open_project_action))
            .on_action(cx.listener(Self::reveal_project_action))
            .on_action(cx.listener(Self::save_project_action))
            .on_action(cx.listener(Self::save_copy_action))
            .on_action(cx.listener(Self::export_audio_action))
            .on_action(cx.listener(Self::undo_edit_action))
            .on_action(cx.listener(Self::redo_edit_action))
            .on_action(cx.listener(Self::loop_action))
            .on_action(cx.listener(Self::palette_action))
            .capture_key_down(cx.listener(Self::modal_key))
            .on_key_down(cx.listener(Self::workspace_key))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .text_color(rgb(theme.text))
            .font_family(crate::ui::theme::UI_FONT);
        if let Some(desktop) = self
            .desktop
            .as_ref()
            .filter(|_| self.document.view.is_none() && self.project.is_none())
        {
            return root
                .child(crate::desktop::welcome::view(self.theme, desktop, cx))
                .when(self.show_about, |d| {
                    d.child(crate::app::about::view(self, cx))
                })
                .when(self.show_shortcuts, |d| {
                    d.child(crate::app::shortcut_help::view(self, cx))
                });
        }
        root = root
            .child(crate::app::pointer_capture::view(cx))
            .child(self.header(window, cx));
        if let Some(diagnostic) = self.active_diagnostic() {
            root = root.child(crate::app::diagnostic_banner::view(self, diagnostic, cx));
        }
        if self.project.is_some() {
            let desktop = self.document.windows.desktop.clone();
            let mut row = div()
                .flex_1()
                .min_h_0()
                .px(px(GUTTER))
                .flex()
                .overflow_hidden();
            if self.document.browser_open && self.workspace.browser_docked {
                row = row
                    .child(
                        theme
                            .island()
                            .h_full()
                            .flex_shrink_0()
                            .child(crate::browser::sidebar::view(self, cx))
                            .child(theme.rim()),
                    )
                    .child(crate::workspace::resize::divider(
                        "browser-width-divider",
                        crate::workspace::state::Axis::Horizontal,
                        crate::workspace::resize::Resize::Browser {
                            width: self.workspace.browser_width,
                        },
                        self,
                        cx,
                    ));
            }
            row = row.child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        canvas(move |area, _, _| desktop.set(area), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(crate::workspace::state::panels(self, window, cx))
                    .child(crate::workspace::windows::internal::overlay(self, cx)),
            );
            if self.code_open() {
                row = row
                    .child(crate::workspace::resize::divider(
                        "code-width-divider",
                        crate::workspace::state::Axis::Horizontal,
                        crate::workspace::resize::Resize::Code {
                            width: self.code.width,
                        },
                        self,
                        cx,
                    ))
                    .child(
                        theme
                            .island()
                            .h_full()
                            .flex_shrink_0()
                            .child(crate::document::code::panel::view(self, window, cx))
                            .child(theme.rim()),
                    );
            }
            root = root.child(row);
        } else if self.code_open() {
            root = root.child(crate::document::code::panel::view(self, window, cx));
        } else {
            root = root.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_center()
                    .gap_4()
                    .child(div().text_lg().child("No project loaded"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme.muted))
                            .child("Waiting for a project build."),
                    )
                    .when(self.document.view.is_some(), |d| {
                        d.child(theme.button("fix-project", "Open source editor").on_click(
                            cx.listener(|this, _, window, cx| this.toggle_code(window, cx)),
                        ))
                    }),
            );
        }
        root.child(crate::playlist::brush::marquee(self))
            .child(crate::browser::sample_drop::ghost(self))
            .child(crate::mixer::plugin_drop::ghost(self))
            .child(self.document_review(cx))
            .child(self.footer(cx))
            .when(self.status_details, |d| d.child(self.status_panel(cx)))
            .when(
                self.piano.snap_menu.is_some()
                    && !self.document.manager.open
                    && !self.document.automation.open,
                |d| d.child(crate::piano::snap::menu(self, cx)),
            )
            .when(self.view_menu.selected.is_some(), |d| {
                d.child(crate::app::view_menu::menu(self, cx))
            })
            .when(self.document.mixer.insert.menu.is_some(), |d| {
                d.child(crate::mixer::inserts::menu_view::menu(self, cx))
            })
            .when(self.pattern_picker.selected.is_some(), |d| {
                d.child(crate::pattern::picker::menu(self, cx))
            })
            .when(self.palette.open, |d| {
                d.child(crate::app::palette::view::view(self, cx))
            })
            .when(self.show_about, |d| {
                d.child(crate::app::about::view(self, cx))
            })
            .when(self.document.export.open, |d| {
                d.child(crate::export::dialog::view(self, cx))
            })
            .when(self.show_shortcuts, |d| {
                d.child(crate::app::shortcut_help::view(self, cx))
            })
            .when(self.close.open, |d| d.child(self.close_review(cx)))
    }
}
