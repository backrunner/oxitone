//! Focus, keyboard navigation and pointer handling for an embedded plugin panel.
use crate::plugin::{appearance::Device, panel::window::PluginWindow};
use gpui::{prelude::*, *};

impl PluginWindow {
    /// Document, local interaction, size and theme changes notify this entity.
    /// Polling transport alone should never rebuild an idle device or a static
    /// source-only panel. VST3 host controls and live displays use runtime state.
    pub(crate) fn reuse_controls(&self, owner: &crate::app::preview::Preview) -> bool {
        if self.tab != super::window::DetailTab::Panel
            || self.choice_open.is_some()
            || self.resource_picker.is_some()
            || self.scroll_drag.is_some()
            || self.request_focus
            || owner
                .document
                .plugin
                .gesture
                .as_ref()
                .is_some_and(|g| g.target == self.target)
        {
            return false;
        }
        if self.device != Device::External {
            // Meters and analyzers signal their own data changes. Reuse the
            // intervening frames without slowing interpolated motion or EQ.
            return !owner.playback.playing
                || self.device == Device::Monitor
                || (!matches!(self.device, Device::Tape | Device::Motion)
                    && !self.has_output_meter()
                    && !self.output_available());
        }
        self.details.as_ref().is_some_and(|details| {
            let id = &details.info.descriptor.plugin_id;
            !id.starts_with("vst3.") && !crate::visualizer::is_visualizer(id)
        })
    }
}

impl Render for PluginWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::capture::panel_frames::rendered_panel();
        let theme = self.theme;
        // Resolve the instance's edit target once per render. The transaction
        // revalidates the target and revision when the user actually edits.
        self.editable = self.owner.upgrade().is_some_and(|owner| {
            let state = owner.read(cx);
            state.document_ready() && state.plugin_configuration_target(&self.target).is_some()
        });
        self.parameter_bounds.borrow_mut().clear();
        self.sample_slots.borrow_mut().clear();
        if self.request_focus {
            self.focus.focus(window, cx);
            self.request_focus = false;
        }
        div()
            .id("plugin-details")
            .size_full()
            .flex()
            .flex_col()
            .font_family(crate::ui::theme::UI_FONT)
            .bg(rgb(theme.bg))
            .text_color(rgb(theme.text))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "escape"
                    && this
                        .owner
                        .upgrade()
                        .is_some_and(|owner| owner.read(cx).document.plugin.gesture.is_some())
                {
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.cancel_plugin_gesture();
                        cx.notify();
                    });
                    cx.stop_propagation();
                    return;
                }
                if key == "f" && event.keystroke.modifiers.platform && this.details.is_some() {
                    this.find_parameters(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if this.find_focused(window, cx) {
                    return;
                }
                if key == "escape" && this.find.is_some() {
                    this.dismiss_find(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if key == "escape" && this.choice_open.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if key == "escape" || (key == "w" && event.keystroke.modifiers.platform) {
                    let id = crate::workspace::windows::manager::WindowId::Plugin(
                        cx.entity_id().as_u64(),
                    );
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.close_internal(id, window, cx);
                        cx.notify();
                    });
                    cx.stop_propagation();
                    return;
                }
                if let Some(shortcut) = crate::app::shortcuts::playback(&event.keystroke) {
                    if !event.is_held || shortcut.repeats() {
                        let _ = this.owner.update(cx, |owner, cx| {
                            owner.playback_shortcut(shortcut);
                            cx.notify();
                        });
                    }
                    cx.stop_propagation();
                    return;
                }
                let delta = match key {
                    "up" => Some(32.),
                    "down" => Some(-32.),
                    "pageup" => Some(f32::from(this.scroll.bounds().size.height)),
                    "pagedown" => Some(-f32::from(this.scroll.bounds().size.height)),
                    "home" => Some(f32::from(this.scroll.max_offset().y)),
                    "end" => Some(-f32::from(this.scroll.max_offset().y)),
                    _ => None,
                };
                if let Some(delta) = delta {
                    this.scroll.set_offset(point(
                        px(0.),
                        (this.scroll.offset().y + px(delta))
                            .clamp(-this.scroll.max_offset().y, px(0.)),
                    ));
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    this.scroll_drag = None;
                }
                if let Some((pointer, offset, scale)) = this.scroll_drag {
                    let next = (offset - (f32::from(event.position.y) - pointer) * scale)
                        .clamp(-f32::from(this.scroll.max_offset().y), 0.);
                    this.scroll.set_offset(point(px(0.), px(next)));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.scroll_drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.scroll_drag = None),
            )
            .child(crate::plugin::panel::window_view::view(
                self, self.width, cx,
            ))
    }
}
