//! The key strip and pointer targets share the exact bounds of the MIDI mapping.
use crate::{
    app::preview::alpha,
    plugin::{panel::window::PluginWindow, plot::dispatch::Region, sample_map::Keyboard},
    ui::{controls::tip, theme::Theme},
};
use gpui::{prelude::*, *};

/// A small tonal variation groups related zones. Reserve strong color for
/// the selected slot and its linked regions.
pub(crate) fn tint(t: Theme, role: usize) -> u32 {
    crate::ui::theme::mix(t.accent, t.secondary, (role % 6) as f32 / 7.)
}

pub(super) fn scale(map: &Keyboard, at: Bounds<Pixels>, t: Theme, window: &mut Window) {
    let width = at.size.width / f32::from(map.last - map.first + 1);
    let gap = px(0.65).min(width * 0.25);
    for note in map.first..=map.last {
        let x = at.left() + width * f32::from(note - map.first);
        if note % 12 == 0 {
            window.paint_quad(fill(
                Bounds::new(point(x, at.top()), size(px(1.), at.size.height)),
                alpha(t.faint, 0.35),
            ));
        }
        let color = match note % 12 {
            1 | 3 | 6 | 8 | 10 => alpha(t.muted, 0.24),
            0 => alpha(t.accent, 0.90),
            _ => alpha(t.text, 0.66),
        };
        let key = Bounds::new(point(x, at.bottom() + px(2.)), size(width - gap, px(9.)));
        window.paint_quad(fill(key, color).corner_radii(px(0.7)));
    }
}

pub(crate) fn overlay(
    map: &Keyboard,
    regions: &[Region],
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let recorded = this.parameter_bounds.clone();
    let mut root = div().absolute().inset_0().child(
        canvas(
            move |at, _, _| {
                recorded.borrow_mut().insert("mapping-area".into(), at);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full(),
    );
    for (index, (region, &anchor)) in regions.iter().zip(&map.assignment).enumerate() {
        let slot = &map.slots[anchor];
        let [x, y, w, h] = region.rect;
        let key = slot.key.clone();
        let tooltip = if slot.uses > 1 {
            format!("{} · Shared sound · {} zones", region.label, slot.uses)
        } else {
            format!("{} · Choose sample", region.label)
        };
        let selected = this.resource_picker.as_ref() == Some(&key);
        let color = tint(t, region.color);
        root = root.child(
            div()
                .id(("mapped-zone", index))
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .rounded(px(1.))
                .cursor_pointer()
                .when(selected, |d| {
                    d.bg(alpha(color, 0.25)).border_2().border_color(rgb(color))
                })
                .hover(move |d| d.bg(alpha(color, 0.18)))
                .tooltip(move |_, cx| tip(t, tooltip.clone(), cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus(window, cx);
                    this.sample_anchor = anchor;
                    this.choice_open = None;
                    this.resource_picker = if this.resource_picker.as_ref() == Some(&key) {
                        None
                    } else {
                        Some(key.clone())
                    };
                    cx.notify();
                })),
        );
    }
    root
}
