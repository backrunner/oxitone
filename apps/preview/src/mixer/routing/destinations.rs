//! Selecting a bus exposes its outgoing sends on the receiving buses. Keep
//! other selections, especially instruments sharing this bus, navigation-only.
use super::{
    gain::{slider, Surface},
    picker::Kind,
    routes::RouteKind,
};
use crate::{
    app::preview::Preview,
    mixer::model::{strips, Strip},
};
use gpui::{prelude::*, *};
use std::collections::HashSet;

pub(crate) struct Destinations<'a> {
    source: &'a Strip,
    available: HashSet<&'a str>,
}

impl<'a> Destinations<'a> {
    pub fn new(this: &'a Preview, selected: &'a Strip) -> Option<Self> {
        if selected.instrument || selected.id == "mix_master" {
            return None;
        }
        let all = strips(this.project.as_ref()?);
        let available = Kind::Send
            .candidates(selected, all)
            .into_iter()
            .map(|s| s.id.as_str())
            .collect();
        Some(Self {
            source: selected,
            available,
        })
    }

    pub fn receiver(
        &self,
        this: &Preview,
        strip: &Strip,
        height: f32,
        cx: &Context<Preview>,
    ) -> Option<Stateful<Div>> {
        if strip.instrument || self.source.id == strip.id {
            return None;
        }
        if let Some(route) = self.source.outputs.iter().find(|r| {
            r.destination == strip.id
                && matches!(
                    r.kind,
                    RouteKind::Send | RouteKind::Sidechain | RouteKind::Master
                )
        }) {
            return Some(slider(this, route, Surface::Receiver, height, cx));
        }
        if !this.document_ready() || !self.available.contains(strip.id.as_str()) {
            return None;
        }
        let src = self.source.id.clone();
        let dst = strip.id.clone();
        let t = this.theme;
        let hint = format!(
            "Send {} to {} · Post-fader, −6.0 dB",
            self.source.name, strip.name
        );
        let key = format!("strip-send-{src}-{dst}");
        Some(
            t.ghost(SharedString::from(key.clone()), "+ Send")
                .relative()
                .h(px(height))
                .w_full()
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(rgb(t.accent))
                .child(crate::mixer::control::measure(this, key))
                .tooltip(move |_, cx| crate::ui::controls::tip(t, hint.clone(), cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.document_ready() && this.selected_scope == src {
                        this.set_bus_send(&src, &dst, 0.5, Some(false), Some(false));
                        this.workspace.route_picker = None;
                    }
                    cx.stop_propagation();
                    cx.notify();
                })),
        )
    }
}
