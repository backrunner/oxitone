//! Hardware displays beside the source diagrams: a needle meter and glowing valves.
//! They appear only in wide windows, so compact paging still covers source diagrams alone.
mod needle;
mod valves;

use crate::{plugin::panel::window::PluginWindow, ui::tokens::font};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Companion {
    Needle,
    Valves,
}

impl Companion {
    pub fn for_plugin(id: &str) -> Option<Self> {
        match id.strip_prefix("oxitone.")? {
            "compressor" | "bus-compressor" | "limiter" | "maximizer" | "utility" => {
                Some(Self::Needle)
            }
            "warmth" | "saturator" => Some(Self::Valves),
            _ => None,
        }
    }
}

pub(super) fn view(
    companion: Companion,
    this: &PluginWindow,
    layout: super::navigation::Layout,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let owner = this.output_label();
    let level = this.levels.needle;
    let (title, caption, help) = match companion {
        Companion::Needle => (
            "Output level",
            format!("{owner} · dBFS"),
            format!("{owner} average and held peak after all inserts"),
        ),
        Companion::Valves => (
            "Valve stage",
            "Drive and output level".into(),
            format!("Glow follows Drive and the {} level", owner.to_lowercase()),
        ),
    };
    let drive = this
        .details
        .as_ref()
        .and_then(|d| {
            d.parameters
                .iter()
                .find(|p| !p.host && p.spec.id == "driveDb")
        })
        .map_or(0., |p| p.fraction());
    let caption = div()
        .text_right()
        .truncate()
        .text_size(px(font::CAPTION))
        .text_color(rgb(t.muted))
        .child(caption);
    div()
        .size_full()
        .flex_grow(1.)
        .flex()
        .flex_col()
        .child(
            layout
                .heading(Some(title.into()), caption, this, cx)
                .id("companion-heading")
                .tooltip(move |_, cx| crate::ui::controls::tip(t, help.clone(), cx)),
        )
        .child(
            div()
                .flex_grow(1.)
                .h(px(120.))
                .px_3()
                .pb_3()
                .flex()
                .flex_col()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |at, _, w, cx| match companion {
                            Companion::Needle => needle::paint(at, level, t, w, cx),
                            Companion::Valves => valves::paint(at, drive, level, t, w),
                        },
                    )
                    .w_full()
                    .flex_1()
                    .min_h_0(),
                )
                .when(companion == Companion::Needle, |d| {
                    d.child(needle::readouts(&this.levels, t))
                }),
        )
}
