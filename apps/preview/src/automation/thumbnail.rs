//! Cached native curve evaluation for Playlist thumbnails.
use crate::engine::model::ViewProject;
use gpui::{prelude::*, *};
use oxitone_core::wire::AutomationCombine;
use oxitone_graph::compile::{lane_beat, CompiledLane};
use oxitone_transport::{CompiledAutomation, EvalContext};
use std::sync::Arc;

impl ViewProject {
    fn curve_preview(&self, id: &str) -> Option<Arc<CompiledLane>> {
        self.automation_previews
            .get_or_init(|| {
                self.snapshot
                    .automation
                    .iter()
                    .filter_map(|lane| {
                        let automation =
                            CompiledAutomation::compile(&lane.source, self.snapshot.seed).ok()?;
                        let start = lane
                            .loop_spec
                            .as_ref()
                            .and_then(|l| l.start_beat)
                            .map_or(0., |b| b.to_f64());
                        let length = lane.loop_spec.as_ref().map(|l| l.length_beats.to_f64());
                        let end = lane.loop_spec.as_ref().and_then(|l| {
                            l.last_beat.map(|b| b.to_f64()).or_else(|| {
                                l.count
                                    .map(|n| start + f64::from(n) * l.length_beats.to_f64())
                            })
                        });
                        Some((
                            lane.id.clone(),
                            Arc::new(CompiledLane {
                                automation,
                                placements: None,
                                combine: AutomationCombine::Replace,
                                loop_start: start,
                                loop_length: length,
                                loop_end: end,
                                last_beat: lane.last_beat.map(|b| b.to_f64()),
                            }),
                        ))
                    })
                    .collect()
            })
            .get(id)
            .cloned()
    }
    /// Normalized curve values at `count + 1` evenly spaced points across a clip.
    fn curve_samples(
        &self,
        id: &str,
        offset: f64,
        length: f64,
        count: usize,
    ) -> Option<Arc<[f32]>> {
        let source = self.curve_preview(id)?;
        let key = (id.to_string(), offset.to_bits(), length.to_bits(), count);
        Some(self.playlist.curves.get(key, || {
            (0..=count)
                .map(|i| {
                    let beat = lane_beat(&source, offset + i as f64 / count as f64 * length);
                    source.automation.value_at(beat, &EvalContext::default()) as f32
                })
                .collect()
        }))
    }
}
pub fn view(
    project: Arc<ViewProject>,
    lane: &str,
    offset: f64,
    length: f64,
    color: u32,
) -> impl IntoElement {
    let lane = lane.to_string();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let count = (width.ceil() as usize).clamp(2, 1024);
            let Some(values) = project.curve_samples(&lane, offset, length, count) else {
                return;
            };
            let mut path = PathBuilder::stroke(px(1.5));
            for (i, value) in values.iter().enumerate() {
                let p = bounds.origin
                    + point(
                        px(i as f32 / count as f32 * width),
                        px(2. + (1. - value) * (height - 4.).max(0.)),
                    );
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            });
        },
    )
    .size_full()
}

#[cfg(test)]
#[path = "../../tests/unit/automation/thumbnail.rs"]
mod tests;
