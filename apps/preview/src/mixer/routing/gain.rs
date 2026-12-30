//! Both send surfaces use the measured rail width and the mixer gain law.
use super::routes::{Route, RouteKind};
use crate::{
    app::preview::{alpha, Preview},
    mixer::{edit::Control, model::db, strip::scale},
    ui::theme::numeric_font,
};
use gpui::{prelude::*, *};

pub(super) fn control(route: &Route) -> Control {
    if route.kind == RouteKind::Master {
        Control::MasterSend
    } else {
        Control::Send {
            destination: route.destination.clone(),
            pre: route.pre_fader,
            sidechain: route.kind == RouteKind::Sidechain,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Surface {
    Receiver,
    Inspector,
}

pub(super) fn slider(
    this: &Preview,
    route: &Route,
    surface: Surface,
    height: f32,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let compact = matches!(surface, Surface::Receiver);
    let t = this.theme;
    let kind = control(route);
    let source = route.source.clone();
    let key = format!(
        "{}-send-{}-{}",
        if compact { "strip" } else { "route" },
        source,
        route.destination
    );
    let drag = key.clone();
    let value = this.mix_value(&source, kind.clone(), route.ratio);
    let fraction = scale::send_position(value) as f32;
    let sidechain = route.kind == RouteKind::Sidechain;
    let tint = if sidechain || route.kind == RouteKind::Master {
        t.gold
    } else {
        t.accent
    };
    let db = db(value);
    let name = if route.kind == RouteKind::Master {
        "Main"
    } else if sidechain {
        "SC"
    } else if route.pre_fader {
        "Pre"
    } else {
        "Send"
    };
    let editable = this.document_ready() && !route.automated;
    let help = format!(
        "{} → {} · {} dB · {}\n{}",
        route.source_name,
        route.destination_name,
        db,
        route.tap(),
        if route.automated {
            "Level follows automation"
        } else if editable {
            "Drag left or right · Shift for precision · Double-click to reset"
        } else {
            "Send level"
        }
    );
    div()
        .id(SharedString::from(key.clone()))
        .w_full()
        .h(px(height))
        .flex_shrink_0()
        .relative()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(if compact { 1. } else { 4. }))
        .rounded(px(3.))
        .bg(alpha(tint, if compact { 0.08 } else { 0. }))
        .child(crate::mixer::control::measure(this, key))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .px(px(if compact { 3. } else { 0. }))
                .text_size(px(if compact { 10. } else { 11. }))
                .line_height(px(if compact { 13. } else { 15. }))
                .child(
                    div()
                        .text_color(rgb(tint))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if compact {
                            name.to_owned()
                        } else if route.automated {
                            "Automated".into()
                        } else {
                            format!("{:.0}%", value * 100.)
                        }),
                )
                .child(
                    div()
                        .font(numeric_font(FontWeight::MEDIUM))
                        .child(format!("{db} dB")),
                ),
        )
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, w, _| {
                    let middle = at.center().y;
                    let width = at.size.width;
                    let h = px(if compact { 3. } else { 4. });
                    let rail = |len| Bounds::new(point(at.left(), middle - h * 0.5), size(len, h));
                    w.paint_quad(fill(rail(width), rgb(t.border_strong)).corner_radii(h * 0.5));
                    if fraction > 0. {
                        w.paint_quad(fill(rail(width * fraction), rgb(tint)).corner_radii(h * 0.5));
                    }
                    let tick = |x: f32, wide: f32| {
                        Bounds::new(
                            point(at.left() + (width - px(wide)) * x, at.top()),
                            size(px(wide), at.size.height),
                        )
                    };
                    w.paint_quad(fill(
                        tick(scale::send_position(0.5) as f32, 1.),
                        alpha(t.text, 0.65),
                    ));
                    if editable {
                        w.paint_quad(
                            fill(tick(fraction, if compact { 3. } else { 5. }), rgb(t.text))
                                .corner_radii(px(1.2)),
                        );
                    }
                },
            )
            .h(px(if compact { 6. } else { 12. }))
            .w_full(),
        )
        .tooltip(move |_, cx| crate::ui::controls::tip(t, help.clone(), cx))
        .when(editable, |d| {
            d.cursor(CursorStyle::ResizeLeftRight)
                .hover(move |s| s.bg(alpha(tint, 0.13)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event, w, cx| {
                        let travel = this
                            .document
                            .mixer
                            .bounds
                            .borrow()
                            .get(&drag)
                            .map_or(120., |r| f64::from(f32::from(r.size.width)));
                        this.workspace_focus.focus(w, cx);
                        this.start_mix_gesture(
                            source.clone(),
                            false,
                            kind.clone(),
                            value,
                            travel,
                            event,
                        );
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        })
        .on_click(|_, _, cx| cx.stop_propagation())
}
