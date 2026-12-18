//! Playlist caption and trim affordances for the current zoom.
use super::{actions::Clip, edit::ResourceKind};
use crate::{app::preview::Preview, ui::tokens::font};
use gpui::{prelude::*, *};

const TITLE_WIDTH: f32 = 40.;
const BADGE_WIDTH: f32 = 108.;

/// Leave the body available for moving even when the two 6-point trim handles
/// would consume the entire clip. Measurements exclude the one-point border.
#[derive(Clone, Copy)]
pub(super) struct ClipLayout {
    pub header: f32,
    pub inset: f32,
    pub handle: Size<Pixels>,
    width: f32,
}

impl ClipLayout {
    pub fn new(width: f32, height: f32) -> Self {
        let inner = (width - 2.).max(0.);
        Self {
            header: if width < TITLE_WIDTH { 5. } else { 16. },
            inset: (inner * 0.12).min(3.),
            handle: size(
                px((inner / 2.).min(6.)),
                px(if inner < 20. { 11. } else { height - 2. }),
            ),
            width,
        }
    }

    fn label_offset(self, hidden: f32) -> f32 {
        hidden.clamp(0., (self.width - 64.).max(0.))
    }

    pub fn caption(
        self,
        this: &Preview,
        clip: &Clip,
        color: u32,
        selected: bool,
    ) -> (Div, Option<SharedString>) {
        let project = this.project.as_ref().unwrap();
        let theme = this.theme;
        let header = if !clip.enabled {
            theme.button
        } else if selected {
            theme.clip_header(color)
        } else {
            theme.clip_body(color, selected, clip.enabled)
        };
        let title = match clip.kind {
            ResourceKind::Pattern => project.pattern_label(&clip.resource),
            ResourceKind::Sample => project
                .snapshot
                .samples
                .iter()
                .find(|s| s.id == clip.resource)
                .and_then(|s| std::path::Path::new(&s.asset_uri).file_name())
                .map_or_else(|| "Audio clip".into(), |n| n.to_string_lossy().into_owned()),
            ResourceKind::Automation => project
                .snapshot
                .automation
                .iter()
                .find(|s| s.id == clip.resource)
                .map_or_else(|| "Automation".into(), |s| project.automation_label(s)),
        };
        let badge = (clip.kind == ResourceKind::Sample).then(|| {
            let source_id = clip.id.strip_prefix("playlist-copy-").unwrap_or(&clip.id);
            let sync = project
                .snapshot
                .sample_clips
                .iter()
                .find(|s| s.id == source_id)
                .and_then(|s| s.tempo_sync);
            match sync {
                Some(oxitone_core::wire::TempoSync::Stretch) => "STRETCH",
                Some(oxitone_core::wire::TempoSync::Repitch) => "REPITCH",
                _ => "AUDIO",
            }
        });

        let tip = (self.width < BADGE_WIDTH).then(|| match badge {
            Some(mode) => format!("{title} · {mode}").into(),
            None => SharedString::from(title.clone()),
        });
        let strip = div()
            .h(px(self.header))
            .flex_shrink_0()
            .bg(rgb(header))
            .when(clip.enabled && !selected, |d| {
                d.border_t_1().border_color(rgb(color))
            });
        if self.width < TITLE_WIDTH {
            return (strip, tip);
        }
        let badge = badge.filter(|_| self.width >= BADGE_WIDTH);
        let left = clip.start as f32 * this.zoom;
        let label = self.label_offset(-f32::from(this.workspace.arrangement.offset().x) - left);
        let ink = if !clip.enabled {
            theme.muted
        } else if selected {
            theme.on_color(header)
        } else {
            theme.clip_title(color)
        };
        let bar = strip
            .pl(px(5. + label))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap_1()
            .overflow_hidden()
            .text_size(px(font::CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(ink))
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when_some(badge, |d, badge| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(font::NANO))
                        .font_weight(FontWeight::BOLD)
                        .opacity(0.75)
                        .child(badge),
                )
            });
        (bar, tip)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/playlist/clip_header.rs"]
mod tests;
