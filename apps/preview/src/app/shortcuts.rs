use crate::{app::preview::Preview, transport::playback::frame};
use gpui::*;
use oxitone_core::Beat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackShortcut {
    Toggle,
    Stop,
    Restart,
    Step(i32, bool),
    Start,
    End,
    Marker(i32),
    Loop,
}
impl PlaybackShortcut {
    pub fn repeats(self) -> bool {
        matches!(self, Self::Step(..) | Self::Marker(_))
    }
}
pub fn playback(key: &Keystroke) -> Option<PlaybackShortcut> {
    use PlaybackShortcut::*;
    let m = key.modifiers;
    if m.platform || m.control {
        return if !m.alt && !m.shift {
            match key.key.as_str() {
                "home" => Some(Start),
                "end" => Some(End),
                _ => None,
            }
        } else {
            None
        };
    }
    if m.alt {
        return match key.key.as_str() {
            "left" => Some(Step(-1, m.shift)),
            "right" => Some(Step(1, m.shift)),
            _ => None,
        };
    }
    if m.shift {
        return (key.key == "space").then_some(Stop);
    }
    match key.key.as_str() {
        "space" => Some(Toggle),
        "enter" => Some(Restart),
        "l" => Some(Loop),
        "[" => Some(Marker(-1)),
        "]" => Some(Marker(1)),
        _ => None,
    }
}

pub fn marker(project: &crate::engine::model::ViewProject, at: u64, direction: i32) -> u64 {
    let positions = project
        .snapshot
        .markers
        .iter()
        .map(|m| frame(project, m.start_beat.to_f64()));
    if direction < 0 {
        positions.filter(|p| *p < at).max().unwrap_or(0)
    } else {
        positions
            .filter(|p| *p > at)
            .min()
            .unwrap_or_else(|| frame(project, project.end()))
    }
}
pub fn step(
    project: &crate::engine::model::ViewProject,
    at: u64,
    direction: i32,
    bar: bool,
) -> u64 {
    let current = project.plan.tempo.frame_to_beat(at);
    let distance = if bar {
        let map = &project.plan.time_signatures;
        let (bar, _) = map.beat_to_bar_beat(current);
        let start = map.bar_beat_to_beat(bar, Beat::ZERO).unwrap();
        let next = map
            .bar_beat_to_beat(bar.saturating_add(1), Beat::ZERO)
            .unwrap_or(start);
        next.to_f64() - start.to_f64()
    } else {
        1.
    };
    frame(
        project,
        (current.to_f64() + f64::from(direction) * distance).clamp(0., project.end()),
    )
}

impl Preview {
    pub fn playback_shortcut(&mut self, shortcut: PlaybackShortcut) {
        use PlaybackShortcut::*;
        let Some(project) = self.project.clone() else {
            return;
        };
        match shortcut {
            Toggle => self.toggle_playback(),
            Stop => self.stop_at_cue(),
            Restart => self.play_from(self.cue_frame),
            Loop => self.toggle_loop(),
            Start => self.locate_frame(0),
            End => self.locate_frame(frame(&project, project.end())),
            Marker(dir) => self.locate_frame(marker(&project, self.position_frame(), dir)),
            Step(dir, bar) => self.locate_frame(step(&project, self.position_frame(), dir, bar)),
        }
    }
}
