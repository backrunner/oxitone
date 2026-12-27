//! The prepared source envelope and grid share the same horizontal clock.
//! Both layers use cached peaks; neither reads project files nor touches playback.
use crate::{
    app::preview::alpha,
    plugin::{
        panel::window::PluginWindow,
        plot::dispatch::{Diagram, Plot},
    },
    ui::{theme::Theme, tokens::font},
};
use gpui::{prelude::*, *};

pub(super) fn paint(plot: &Plot, at: Bounds<Pixels>, t: Theme, window: &mut Window) {
    let Some(wave) = &plot.waveform else {
        return;
    };
    let grid = plot.diagram == Diagram::SliceGrid;
    let height = at.size.height * if grid { 0.52 } else { 1. };
    let mid = at.top() + height * 0.5;
    let bins = wave.overview(f32::from(at.size.width).max(1.) as usize);
    let dx = at.size.width / bins.len().max(1) as f32;
    let start = plot.handles.first().map_or(0., |h| h.position.0);
    for (i, (lo, hi)) in bins.iter().enumerate() {
        let fraction = i as f32 / bins.len() as f32;
        let color = if fraction < start { t.faint } else { t.accent };
        let peak = height * 0.48;
        let b = Bounds::new(
            point(at.left() + dx * i as f32, mid - peak * *hi),
            size(dx.max(px(1.)), (peak * (hi - lo)).max(px(0.6))),
        );
        window.paint_quad(fill(b, alpha(color, 0.86)));
    }
    let rule = |x: f32, color, window: &mut Window| {
        window.paint_quad(fill(
            Bounds::new(
                at.origin + point(at.size.width * x, px(0.)),
                size(px(1.5), height),
            ),
            color,
        ));
    };
    if grid {
        for (index, region) in plot.regions.iter().enumerate() {
            let x = region.rect[0];
            if index % 2 == 1 {
                window.paint_quad(fill(
                    Bounds::new(
                        at.origin + point(at.size.width * x, px(0.)),
                        size(at.size.width * region.rect[2], at.size.height),
                    ),
                    alpha(t.accent, 0.06),
                ));
            }
            rule(x, alpha(t.text, 0.42), window);
        }
    } else {
        rule(start, alpha(t.accent, 1.), window);
    }
}

fn sharp(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}

/// Accidentals occupy the upper 60% of a keyboard and straddle two whites.
fn key_at(x: f32, y: f32) -> u8 {
    let x = x.clamp(0., 1.) * 75.;
    let mut white = 0.;
    let mut selected = 0;
    for key in 0..=127 {
        if sharp(key) {
            if y <= 0.6 && (x - white).abs() <= 0.32 {
                return key;
            }
        } else {
            if white <= x {
                selected = key;
            }
            white += 1.;
        }
    }
    selected
}

pub(crate) fn keys(
    this: &PluginWindow,
    root: u8,
    enabled: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let bounds = this.parameter_bounds.clone();
    let area = div()
        .id("sample-root")
        .relative()
        .flex_1()
        .h(px(27.))
        .when(enabled, |d| d.cursor_pointer())
        .tooltip(move |_, cx| crate::ui::controls::tip(t, "Set the sample's root note", cx))
        .child(
            canvas(
                move |at, _, _| {
                    bounds.borrow_mut().insert("sample-root".into(), at);
                },
                move |at, _, w, _| {
                    let step = at.size.width / 75.;
                    for black in [false, true] {
                        let mut white = 0.;
                        for key in 0..=127 {
                            let is_sharp = sharp(key);
                            if is_sharp == black {
                                let x = at.left() + step * (white - if black { 0.32 } else { 0. });
                                let width = if black { step * 0.64 } else { step - px(0.5) };
                                let height = at.size.height * if black { 0.6 } else { 1. };
                                let color = if key == root {
                                    t.accent
                                } else if black {
                                    0x11141b
                                } else {
                                    0xb4bac3
                                };
                                w.paint_quad(fill(
                                    Bounds::new(point(x, at.top()), size(width, height)),
                                    rgb(color),
                                ));
                            }
                            if !is_sharp {
                                white += 1.;
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
            if !enabled {
                return;
            }
            let Some(area) = this.parameter_bounds.borrow().get("sample-root").copied() else {
                return;
            };
            let offset = e.position() - area.origin;
            let key = key_at(offset.x / area.size.width, offset.y / area.size.height);
            this.focus(window, cx);
            let Some(p) = this.details.as_ref().and_then(|d| {
                d.parameters
                    .iter()
                    .find(|p| !p.host && p.spec.id == "rootKey")
            }) else {
                return;
            };
            if p.value == f64::from(key) {
                return;
            }
            let _ = this.owner.update(cx, |owner, cx| {
                owner.set_plugin_parameter(&this.target, &this.identity, p, f64::from(key));
                cx.notify();
            });
        }));
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .pb_2()
        .h(px(35.))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .w(px(55.))
                .child(format!("Root {}", crate::piano::layout::note_name(root))),
        )
        .child(area)
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/graph/sample.rs"]
mod tests;
