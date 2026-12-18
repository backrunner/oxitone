//! Native title drag area stays separate from navigation and project actions.
use crate::app::preview::Preview;
use crate::ui::tokens::{font, size as token_size};
use gpui::{prelude::*, *};

const TITLEBAR_BORDER: f32 = 1.;
const MACOS_TRAFFIC_LIGHT_PADDING: f32 = 92.;

/// Compute the top-left origin GPUI uses to place macOS traffic lights so they
/// share the vertical midline of the titlebar's content interior (above the 1px
/// bottom divider) and sit symmetrically in the top-left corner.
pub(crate) fn traffic_light_position_for(button: Size<Pixels>) -> Point<Pixels> {
    let inner = token_size::TITLEBAR - TITLEBAR_BORDER;
    point(
        px((inner - f32::from(button.width)) * 0.5),
        px((inner - f32::from(button.height)) * 0.5),
    )
}

pub(crate) fn traffic_light_position() -> Point<Pixels> {
    traffic_light_position_for(crate::workspace::windows::drag::traffic_light_button_size())
}

impl Preview {
    pub(crate) fn header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let archive = self
            .document
            .view
            .as_ref()
            .and_then(|view| view.archive_path.as_ref());
        let name = archive
            .and_then(|path| std::path::Path::new(path).file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.project.as_ref().and_then(|p| p.snapshot.name.clone()))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Untitled".into());
        let wide = window.viewport_size().width >= px(1240.);
        let title = div()
            .h(px(crate::ui::tokens::size::TITLEBAR))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pr_3()
            .gap(px(10.))
            .bg(rgb(theme.panel))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(
                div()
                    .id("window-drag-region")
                    .window_control_area(WindowControlArea::Drag)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pl(px(
                        if cfg!(target_os = "macos") && !window.is_fullscreen() {
                            MACOS_TRAFFIC_LIGHT_PADDING
                        } else {
                            20.
                        },
                    ))
                    .flex()
                    .items_center()
                    .gap_2()
                    .on_mouse_down(MouseButton::Left, |event, window, cx| {
                        if !window.is_fullscreen() {
                            if event.click_count == 2 {
                                window.titlebar_double_click();
                            } else {
                                start_drag(window, cx);
                            }
                        }
                    })
                    .when(wide, |d| {
                        d.child(
                            svg()
                                .path("oxitone-mark.svg")
                                .size(px(20.))
                                .flex_shrink_0()
                                .text_color(rgb(theme.accent)),
                        )
                    })
                    .child(
                        div().min_w_0().child(
                            div()
                                .text_size(px(font::TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(name),
                        ),
                    )
                    .when(
                        self.document.view.as_ref().is_some_and(|v| v.modified),
                        |d| {
                            d.child(
                                div()
                                    .size(px(6.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(theme.gold)),
                            )
                        },
                    ),
            )
            .child(self.title_transport(wide, cx))
            .child(crate::app::header_workflow::view(self, cx))
            .child(theme.separator())
            .child(crate::app::master_monitor::view(self, wide))
            .child(self.header_tools(cx));
        title
    }
}

pub(crate) use crate::workspace::windows::drag::start_drag;

#[cfg(test)]
#[path = "../../../tests/unit/workspace/windows/chrome.rs"]
mod tests;
