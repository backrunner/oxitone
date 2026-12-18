//! Window capture keeps gestures alive across sibling hitboxes and outside their starting panel.
use crate::app::preview::Preview;
use gpui::{prelude::*, *};

pub fn cancel(this: &mut Preview) {
    this.cancel_plugin_gesture();
    this.document.gesture = None;
    this.document.notes.marquee = None;
    this.document.playlist.drag = None;
    this.document.browser.drag = None;
    this.document.playlist.brush = None;
    this.cancel_mix_gesture();
    this.document.mixer.insert.drag = None;
    this.document.mixer.insert.library = None;
    this.document.automation.gesture = None;
    if let Some(crate::workspace::state::Gesture::Resize { region, .. }) =
        this.workspace.gesture.take()
    {
        crate::workspace::resize::apply(this, region, point(px(0.), px(0.)));
    }
    this.document.windows.cancel();
}

pub fn view(cx: &Context<Preview>) -> impl IntoElement {
    let entity = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let focused = entity.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let _ = focused.update(cx, |this, cx| {
                    this.document.browser.focused = false;
                    this.document.playlist.focused = this
                        .document
                        .playlist
                        .viewport
                        .get()
                        .contains(&event.position)
                        && this.document.windows.hit(event.position).is_none();
                    if this.view_menu.selected.is_some()
                        || this.pattern_picker.selected.is_some()
                        || this.document.mixer.insert.menu.is_some()
                        || this.show_about
                        || this.document.export.open
                    {
                        return;
                    }
                    if this.document.tempo.input.is_some()
                        && !this.document.tempo.bounds.get().contains(&event.position)
                    {
                        this.document.tempo.input = None;
                        cx.notify();
                    }
                    if this.close.open || this.show_shortcuts {
                        return;
                    }
                    if let Some(id) = this.document.windows.hit(event.position) {
                        if this.document.windows.state(id).z != this.document.windows.next_z {
                            this.document.windows.focus(id);
                            cx.notify();
                        }
                    }
                });
            });
            let moving = entity.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let _ = moving.update(cx, |this, cx| {
                    if this.close.open
                        || this.document.export.open
                        || this.show_shortcuts
                        || this.show_about
                        || this.view_menu.selected.is_some()
                        || this.pattern_picker.selected.is_some()
                        || this.document.mixer.insert.menu.is_some()
                    {
                        return;
                    }
                    let active = this.workspace.gesture.is_some()
                        || this.document.playlist.brush.is_some()
                        || this.document.browser.drag.is_some()
                        || this.document.plugin.gesture.is_some()
                        || this.document.windows.drag.is_some()
                        || this.document.playlist.drag.is_some()
                        || this.document.mixer.gesture.is_some()
                        || this.document.mixer.insert.drag.is_some()
                        || this.document.mixer.insert.library.is_some()
                        || this.document.gesture.is_some()
                        || this.document.notes.marquee.is_some()
                        || this.document.automation.gesture.is_some();
                    if !active {
                        return;
                    }
                    if event.pressed_button.is_some() {
                        this.document.windows.move_drag(event.position);
                        this.move_playlist(event);
                        this.move_playlist_tool(event);
                        this.move_sample(event, cx);
                        this.move_mix(event);
                        this.move_insert_drag(event.position);
                        this.move_plugin_drop(event.position);
                        if event.pressed_button == Some(MouseButton::Left) {
                            this.move_plugin_parameter(event);
                        }
                        if this.document.automation.gesture.is_some() {
                            this.move_curve(event.position, event.modifiers.shift);
                        }
                        if this.document.gesture.is_some() || this.document.notes.marquee.is_some()
                        {
                            this.move_note(event);
                        }
                        if this.workspace.gesture.is_some() {
                            this.move_gesture(event, window);
                        }
                    }
                    cx.notify();
                    cx.stop_propagation();
                });
            });
            let released = entity.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture
                    || !matches!(
                        event.button,
                        MouseButton::Left | MouseButton::Right | MouseButton::Middle
                    )
                {
                    return;
                }
                let _ = released.update(cx, |this, cx| {
                    if this.close.open
                        || this.document.export.open
                        || this.show_shortcuts
                        || this.show_about
                        || this.view_menu.selected.is_some()
                        || this.pattern_picker.selected.is_some()
                        || this.document.mixer.insert.menu.is_some()
                    {
                        return;
                    }
                    if this.workspace.gesture.is_some()
                        || this.document.playlist.brush.is_some()
                        || this.document.browser.drag.is_some()
                        || this.document.plugin.gesture.is_some()
                        || this.document.windows.drag.is_some()
                        || this.document.playlist.drag.is_some()
                        || this.document.mixer.gesture.is_some()
                        || this.document.mixer.insert.drag.is_some()
                        || this.document.mixer.insert.library.is_some()
                        || this.document.gesture.is_some()
                        || this.document.notes.marquee.is_some()
                        || this.document.automation.gesture.is_some()
                    {
                        if let Some(crate::workspace::state::Gesture::Overview(pan)) =
                            this.workspace.gesture.take()
                        {
                            if event.button == MouseButton::Left {
                                pan.release(this, event.position.x);
                            }
                        }
                        if event.button == MouseButton::Left {
                            this.move_plugin_parameter(&MouseMoveEvent {
                                position: event.position,
                                modifiers: event.modifiers,
                                ..Default::default()
                            });
                            this.finish_plugin_parameter();
                        }
                        this.document.windows.end_drag();
                        this.move_playlist(&MouseMoveEvent {
                            position: event.position,
                            modifiers: event.modifiers,
                            pressed_button: Some(event.button),
                            ..Default::default()
                        });
                        this.finish_playlist();
                        this.move_playlist_tool(&MouseMoveEvent {
                            position: event.position,
                            modifiers: event.modifiers,
                            ..Default::default()
                        });
                        this.finish_playlist_tool();
                        this.move_sample(
                            &MouseMoveEvent {
                                position: event.position,
                                modifiers: event.modifiers,
                                ..Default::default()
                            },
                            cx,
                        );
                        this.finish_sample();
                        this.move_mix(&MouseMoveEvent {
                            position: event.position,
                            modifiers: event.modifiers,
                            ..Default::default()
                        });
                        this.finish_mix();
                        if event.button == MouseButton::Left {
                            this.move_insert_drag(event.position);
                            this.finish_insert_drag(cx);
                            this.move_plugin_drop(event.position);
                            this.finish_plugin_drop();
                        }
                        this.move_note(&MouseMoveEvent {
                            position: event.position,
                            modifiers: event.modifiers,
                            pressed_button: Some(event.button),
                            ..Default::default()
                        });
                        this.finish_note();
                        this.finish_automation();
                        cx.notify();
                        cx.stop_propagation();
                    }
                });
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size(px(0.))
}
