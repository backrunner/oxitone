//! Compose the desktop, diagnostics and modal layers; state is owned by Preview.
use crate::{app::preview::Preview, ui::island::GUTTER};
use gpui::{prelude::*, *};

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probe = crate::capture::panel_frames::begin_render(self.document.plugin.stamp);
        if self.close.open || self.document.export.open || self.show_shortcuts || self.show_about {
            self.view_menu.selected = None;
            self.pattern_picker.selected = None;
            self.palette.open = false;
            crate::app::pointer_capture::cancel(self);
        }
        let theme = self.theme;
        // Local navigation and focus requests can arrive between document events.
        if self.code_open() && !self.close.open {
            self.sync_code(window, cx);
        }
        self.prepare_chain(window, cx);
        // Hit tests only use zones painted in this frame, including virtualized devices.
        self.document.mixer.insert.bounds.borrow_mut().clear();
        self.document.mixer.bounds.borrow_mut().clear();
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
            let width = f32::from(window.viewport_size().width);
            root = root.child(crate::app::diagnostic_banner::view(
                self, diagnostic, width, cx,
            ));
        }
        if self.project.is_some() {
            let widths = super::layout::WorkspaceWidths::new(
                f32::from(window.viewport_size().width),
                (self.document.browser_open && self.workspace.browser_docked)
                    .then_some(self.workspace.browser_width),
                self.code_open().then_some(self.code.width),
            );
            let desktop = self.document.windows.desktop.clone();
            let mut row = div()
                .flex_1()
                .min_h_0()
                .px(px(GUTTER))
                .flex()
                .overflow_hidden();
            if let Some(width) = widths.browser {
                row = row
                    .child(
                        theme
                            .island()
                            .h_full()
                            .flex_shrink_0()
                            .child(crate::browser::sidebar::view(self, width, cx))
                            .child(theme.rim()),
                    )
                    .child(crate::workspace::resize::divider(
                        "browser-width-divider",
                        crate::workspace::state::Axis::Horizontal,
                        crate::workspace::resize::Resize::Browser { width },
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
                    .child(crate::workspace::state::panels(
                        self,
                        widths.desktop,
                        window,
                        cx,
                    ))
                    .child(crate::workspace::windows::internal::overlay(self, cx)),
            );
            if let Some(width) = widths.code {
                row = row
                    .child(crate::workspace::resize::divider(
                        "code-width-divider",
                        crate::workspace::state::Axis::Horizontal,
                        crate::workspace::resize::Resize::Code { width },
                        self,
                        cx,
                    ))
                    .child(
                        theme
                            .island()
                            .h_full()
                            .flex_shrink_0()
                            .child(crate::document::code::panel::view(self, width, cx))
                            .child(theme.rim()),
                    );
            }
            root = root.child(row);
        } else if self.code_open() {
            // No accepted graph yet. Give the repair editor all remaining space.
            root = root.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(crate::document::code::panel::view(
                        self,
                        f32::from(window.viewport_size().width),
                        cx,
                    )),
            );
        } else {
            root = root.child(crate::ui::loading::workspace(self, cx));
        }
        root.child(crate::playlist::brush::marquee(self))
            .child(crate::browser::sample_drop::ghost(self))
            .child(crate::mixer::plugin_drop::ghost(self))
            .child(self.document_review(cx))
            .child(self.footer(cx))
            .when(self.status_details, |d| d.child(self.status_panel(cx)))
            .when_some(
                self.piano
                    .tool_menu
                    .filter(|_| !self.document.manager.open && !self.document.automation.open),
                |d, menu| d.child(menu.view(self, cx)),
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
            .when_some(probe, |root, frame| root.child(frame.marker()))
    }
}
