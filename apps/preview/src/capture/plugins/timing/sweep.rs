//! Locate a real, continuous control, even when the first compact section only has menus.
use super::{Display, PluginWindow};
use crate::plugin::layout::{model::Control, synth::visibility};
use gpui::*;

pub(super) struct Sweep {
    pub(super) id: String,
    pub(super) original: f64,
    pub(super) start: Point<Pixels>,
    horizontal: bool,
    direction: f32,
}

impl Sweep {
    pub(super) async fn prepare(
        handle: AnyWindowHandle,
        panel: &Entity<PluginWindow>,
        display: &mut Display<'_>,
        cx: &mut AsyncApp,
    ) {
        let count = cx.update(|cx| {
            panel
                .read(cx)
                .sections()
                .map_or(0, |page| page.groups.len())
        });
        for next in 1..count {
            let Some(at) = cx.update(|cx| {
                let p = panel.read(cx);
                if Self::visible(p).is_some() {
                    return None;
                }
                Some(p.parameter_bounds.borrow()[&format!("section-{next}")].center())
            }) else {
                break;
            };
            for kind in [0, 2] {
                cx.update_window(handle, |_, window, cx| {
                    super::super::builtin::pointer(window, at, kind, cx);
                })
                .unwrap();
                display.wait(cx, 80).await;
            }
            cx.update(|cx| assert_eq!(panel.read(cx).section, next));
        }
    }

    pub(super) fn select(panel: &PluginWindow) -> Self {
        Self::visible(panel).unwrap_or_else(|| {
            panic!(
                "no visible continuous control {:?} on {} / {} section {}",
                std::env::var("OXITONE_PREVIEW_CAPTURE_PANEL_PARAMETER").ok(),
                panel.identity,
                panel.page,
                panel.section,
            )
        })
    }

    fn visible(panel: &PluginWindow) -> Option<Self> {
        let page = panel
            .panel
            .as_ref()
            .unwrap()
            .pages
            .iter()
            .find(|p| p.id == panel.page)
            .unwrap();
        let details = panel.details.as_ref().unwrap();
        let synth = visibility::bundled(details);
        let bounds = panel.parameter_bounds.borrow();
        let requested = std::env::var("OXITONE_PREVIEW_CAPTURE_PANEL_PARAMETER").ok();
        let candidates = page.groups.iter().flat_map(|g| &g.controls);
        for item in candidates {
            let control = if synth && !item.visual() {
                visibility::control(item).into_owned()
            } else {
                item.clone()
            };
            let (parameter, horizontal) = match control {
                Control::Knob { parameter, .. } => (parameter, false),
                Control::Fader { parameter, .. } => (parameter, true),
                _ => continue,
            };
            if requested.as_ref().is_some_and(|id| id != &parameter) {
                continue;
            }
            let Some(area) = bounds.get(&format!("plugin:{parameter}")) else {
                continue;
            };
            let p = details
                .parameters
                .iter()
                .find(|p| !p.host && p.spec.id == parameter)
                .unwrap();
            return Some(Self {
                id: parameter,
                start: area.center(),
                original: p.value,
                horizontal,
                direction: if p.fraction() > 0.5 { -1. } else { 1. },
            });
        }
        None
    }

    pub(super) fn at(&self, step: usize) -> Point<Pixels> {
        let mut at = self.start;
        let distance = px(self.direction * (20. - (20. - (step % 40) as f32).abs()) * 3.);
        if self.horizontal {
            at.x += distance;
        } else {
            at.y -= distance;
        }
        at
    }

    pub(super) fn value(&self, panel: &PluginWindow) -> f64 {
        panel
            .details
            .as_ref()
            .unwrap()
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == self.id)
            .unwrap()
            .value
    }
}
