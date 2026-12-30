//! The selected connection is always a navigation row. Alternatives are separate actions.
use crate::{
    app::preview::Preview,
    mixer::model::Strip,
    ui::{
        controls::tip,
        icons::{icon, Icon},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Output,
    Send,
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/routing/picker.rs"]
mod tests;

pub(crate) const DESTINATION_HEIGHT: f32 = 26.;

/// A new edge to any upstream source would close a loop. Include detector
/// and insert routes. The engine still validates the complete graph on edit.
fn upstream<'a>(source: &'a str, strips: &'a [Strip]) -> std::collections::HashSet<&'a str> {
    use std::collections::{HashMap, HashSet};
    let mut inputs: HashMap<&str, Vec<&str>> = HashMap::new();
    for bus in strips.iter().filter(|s| !s.instrument) {
        for r in &bus.outputs {
            if r.destination != "mix_master" {
                inputs.entry(&r.destination).or_default().push(&r.source);
            }
        }
    }
    let mut seen = HashSet::new();
    let mut work = vec![source];
    while let Some(id) = work.pop() {
        if seen.insert(id) {
            if let Some(next) = inputs.get(id) {
                work.extend(next.iter().copied());
            }
        }
    }
    seen
}

impl Kind {
    pub(super) fn candidates<'a>(self, source: &Strip, strips: &'a [Strip]) -> Vec<&'a Strip> {
        let blocked = (self == Self::Send).then(|| upstream(&source.id, strips));
        let active = source
            .output()
            .map_or("mix_master", |r| r.destination.as_str());
        strips
            .iter()
            .filter(|s| {
                if s.instrument || s.id == source.id {
                    return false;
                }
                match self {
                    Self::Output => s.id != active,
                    Self::Send => {
                        !source.instrument
                            && source.id != "mix_master"
                            && s.id != "mix_master"
                            && !blocked
                                .as_ref()
                                .is_some_and(|ids| ids.contains(s.id.as_str()))
                            && !source.sends().any(|r| r.destination == s.id)
                    }
                }
            })
            .collect()
    }

    pub(super) fn view(
        self,
        this: &Preview,
        source: &Strip,
        strips: &[Strip],
        cx: &Context<Preview>,
    ) -> Option<Div> {
        if !this.document_ready() {
            return None;
        }
        let choices = self.candidates(source, strips);
        if choices.is_empty() {
            return None;
        }
        let t = this.theme;
        let open = this.workspace.route_picker == Some(self);
        let (id, label) = match self {
            Self::Output => ("route-change", "Change output"),
            Self::Send => ("route-add", "Add send"),
        };
        let measured = this.workspace.route_anchors[self as usize].clone();
        let header = t
            .ghost(id, "")
            .relative()
            .child(
                canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
            .w_full()
            .h(px(24.))
            .px_2()
            .gap_2()
            .child(icon(
                if open {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                t.muted,
            ))
            .child(div().flex_1().child(label))
            .child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .child(choices.len().to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.workspace.route_picker = (!open).then_some(self);
                cx.notify();
            }));
        let mut list = div().flex().flex_col().child(header);
        if open {
            for dest in choices {
                let src = source.id.clone();
                let dst = dest.id.clone();
                let name = dest.name.clone();
                let prefix = if self == Self::Send {
                    "add-send"
                } else {
                    "route-bus"
                };
                list = list.child(
                    t.ghost(SharedString::from(format!("{prefix}-{src}-{dst}")), "")
                        .px_2()
                        .h(px(DESTINATION_HEIGHT))
                        .w_full()
                        .gap_2()
                        .child(icon(
                            if self == Self::Output {
                                Icon::Output
                            } else {
                                Icon::Plus
                            },
                            this.strip_tint(dest),
                        ))
                        .child(div().min_w_0().flex_1().truncate().child(name.clone()))
                        .tooltip(move |_, cx| tip(t, name.clone(), cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.workspace.route_picker = None;
                            match self {
                                Self::Output => this.route_channel_to_bus(&src, &dst),
                                Self::Send => {
                                    this.set_bus_send(&src, &dst, 0.5, Some(false), Some(false))
                                }
                            }
                            cx.stop_propagation();
                            cx.notify();
                        })),
                );
            }
        }
        Some(list)
    }
}
