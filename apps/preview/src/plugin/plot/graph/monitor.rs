//! EQ and filter windows can display their owner's *output* behind the source response.
//! There is no per-effect signal tap here. The two plots have independent vertical axes.
use crate::{
    app::preview::{alpha, Preview},
    engine::output_spectrum::Curve,
    plugin::{
        appearance::Device,
        details::DetailTarget,
        panel::window::{DetailTab, PluginWindow},
    },
    ui::{theme::Theme, tokens::font},
};
use gpui::{prelude::*, *};
use std::sync::Arc;

#[derive(Default)]
pub struct Monitor {
    pub hidden: bool,
    pub curve: Option<Curve>,
}

impl PluginWindow {
    pub fn output_label(&self) -> &'static str {
        match self.target {
            DetailTarget::BusInsert(ref id, _) if id == "mix_master" => "Master out",
            DetailTarget::BusInsert(_, _) => "Bus out",
            _ => "Channel out",
        }
    }

    pub fn output_available(&self) -> bool {
        self.device == Device::Tone
            && self.tab == DetailTab::Panel
            && self.panel.as_ref().is_some_and(|p| {
                matches!(
                    p.plugin_id.as_str(),
                    "oxitone.eq"
                        | "oxitone.dynamic-eq"
                        | "oxitone.filter"
                        | "oxitone.nonlinear-filter"
                )
            })
            && (self.width >= 720. || self.compact_plot == 0)
    }

    pub fn observe_output(&mut self, owner: &Preview) -> bool {
        let next = if owner.playback.playing && !self.monitor.hidden && self.output_available() {
            owner
                .analysis
                .get(self.target.owner())
                .and_then(|n| n.output.request(self.project.snapshot.sample_rate as f64))
        } else {
            None
        };
        let changed = match (&self.monitor.curve, &next) {
            (None, None) => false,
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            _ => true,
        };
        self.monitor.curve = next;
        changed
    }
}

pub fn toggle(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Stateful<Div> {
    let t = this.screen_theme();
    let active = !this.monitor.hidden;
    let color = if active { t.secondary } else { t.muted };
    let label = this.output_label();
    let compact = this.width < 420.;
    let bounds = this.parameter_bounds.clone();
    t.ghost("output-spectrum", "")
        .h(px(26.))
        .px_1()
        .gap_1()
        .relative()
        .child(Device::Monitor.glyph(color, 16.))
        .child(if compact {
            "dBFS".into()
        } else {
            format!("{label} · dBFS")
        })
        .text_color(rgb(color))
        .text_size(px(font::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .flex_shrink_0()
        .w(px(if compact { 66. } else { 134. }))
        .tooltip(move |_, cx| {
            crate::ui::controls::tip(
                t,
                format!(
                    "{} {label} spectrum · stereo peak after all inserts",
                    if active { "Hide" } else { "Show" },
                ),
                cx,
            )
        })
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert("output-spectrum".into(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus(window, cx);
            this.monitor.hidden = !this.monitor.hidden;
            this.monitor.curve = None;
            cx.notify();
        }))
}

pub fn paint(curve: &Curve, at: Bounds<Pixels>, theme: Theme, window: &mut Window, cx: &mut App) {
    let color = theme.secondary;
    for (i, label) in ["0", "−24", "−48", "−72", "−96"].into_iter().enumerate() {
        let p = at.origin
            + point(
                at.size.width + px(9.),
                at.size.height * (i as f32 / 4.) - px(6.),
            );
        super::labels::text(label, p, color, None, window, cx);
    }
    if !curve.iter().any(|p| p.1 < 1.) {
        return;
    }
    window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
        super::paint::area(
            at,
            curve,
            1.,
            alpha(color, if theme.dark { 0.16 } else { 0.12 }),
            window,
        );
        crate::plugin::plot::visuals::trace(
            at,
            curve.iter().copied(),
            alpha(color, 0.65).into(),
            1.15,
            window,
        );
    });
}
