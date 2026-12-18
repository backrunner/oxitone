//! Static project tempo input. Automation and tempo-map edits keep their own authoring semantics.
use crate::ui::tokens::font;
use crate::{
    app::preview::Preview,
    document::project_edit::ProjectEdit,
    document::wire::DocumentOperation,
    mixer::automation::{AutomationTarget, ParameterAutomation},
};
use gpui::{prelude::*, *};
#[derive(Default)]
pub struct TempoUi {
    pub input: Option<String>,
    pub select_all: bool,
    pub reveal_tempo: bool,
    pub bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
}
impl Preview {
    fn static_tempo(&self) -> bool {
        self.project.as_ref().is_some_and(|p| {
            p.snapshot.tempo_map.len() == 1
                && !p.snapshot.automation.iter().any(|l| {
                    l.target.entity_id == p.snapshot.id && l.target.parameter_id == "tempo"
                })
        })
    }
    pub fn tempo_key(&mut self, event: &KeyDownEvent) -> bool {
        let Some(text) = self.document.tempo.input.as_mut() else {
            return false;
        };
        let key = &event.keystroke;
        let command = key.modifiers.platform || key.modifiers.control;
        match key.key.as_str() {
            "escape" => self.document.tempo.input = None,
            "enter" => {
                if let Ok(bpm) = text.parse::<f64>() {
                    if (20. ..=999.).contains(&bpm) && self.document_ready() {
                        self.document.tempo.input = None;
                        self.document_request(DocumentOperation::Project {
                            edit: ProjectEdit::Tempo { bpm },
                        });
                    }
                }
            }
            "a" if command => self.document.tempo.select_all = true,
            "backspace" | "delete" => {
                if self.document.tempo.select_all {
                    text.clear();
                } else {
                    text.pop();
                }
                self.document.tempo.select_all = false;
            }
            _ if !command && !key.modifiers.alt => {
                let value = event.keystroke.key_char.as_deref().unwrap_or(&key.key);
                if value.chars().all(|c| c.is_ascii_digit() || c == '.') && text.len() < 12 {
                    if self.document.tempo.select_all {
                        text.clear();
                    }
                    text.push_str(value);
                    self.document.tempo.select_all = false;
                }
            }
            _ => {}
        }
        true
    }

    /// Create a flat Playlist tempo automation clip at `bpm` across the arrangement.
    pub fn automate_tempo(&mut self, bpm: f64) {
        if !self.document_ready() {
            return;
        }
        let Some(project) = &self.project else {
            return;
        };
        let end = project.plan.content_end_beat.to_f64().ceil().max(4.0);
        let value =
            ((bpm.clamp(20.0, 999.0) / 20.0).ln() / (999.0_f64 / 20.0).ln()).clamp(0.0, 1.0);
        self.document.tempo.input = None;
        self.document.tempo.reveal_tempo = true;
        self.document_request(DocumentOperation::AutomateParameter {
            edit: ParameterAutomation {
                target: AutomationTarget::Project,
                scope: "project".into(),
                parameter: "tempo".into(),
                value,
                interpolation: None,
                start_beat: 0.0,
                duration_beats: end,
                track_name: "Tempo".into(),
            },
        });
    }

    pub fn reveal_tempo_automation(&mut self) {
        if !self.document.tempo.reveal_tempo {
            return;
        }
        let Some(project) = &self.project else {
            return;
        };
        if let Some(lane) =
            project.snapshot.automation.iter().find(|l| {
                l.target.entity_id == project.snapshot.id && l.target.parameter_id == "tempo"
            })
        {
            self.document.tempo.reveal_tempo = false;
            self.document.automation.selected = Some(lane.id.clone());
            self.document.automation.open = true;
            self.document
                .windows
                .focus(crate::workspace::windows::manager::WindowId::Automation);
        }
    }
}
pub fn view(this: &Preview, bpm: f64, cx: &Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let editable = this.document_ready() && this.static_tempo();
    let bounds = this.document.tempo.bounds.clone();
    let editing = this.document.tempo.input.is_some();
    let meter = this.project.as_ref().map(|p| {
        let beat = oxitone_core::Beat::from_f64(p.beat(this.position_frame()))
            .unwrap_or(oxitone_core::Beat::ZERO);
        p.plan.time_signatures.signature_at(beat)
    });
    t.display()
        .id("project-tempo")
        .relative()
        .bg(rgb(t.panel))
        .border_color(rgb(t.panel))
        .h(px(32.))
        .px_2()
        .gap(px(6.))
        .child(
            canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .when(editing, |d| d.bg(rgb(t.inset)).border_color(rgb(t.accent)))
        .when(editable, |d| {
            d.cursor(CursorStyle::IBeam)
                .hover(move |s| s.border_color(rgb(t.muted)))
        })
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(3.))
                .child(
                    div()
                        .min_w(px(36.))
                        .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                        .text_size(px(font::TITLE))
                        .text_color(rgb(if editing { t.accent } else { t.text }))
                        .child(
                            this.document
                                .tempo
                                .input
                                .clone()
                                .unwrap_or_else(|| format!("{bpm:.1}")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(font::MICRO))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(t.muted))
                        .child("BPM"),
                ),
        )
        .when_some(meter, |d, [numerator, denominator]| {
            d.child(t.separator().h(px(14.))).child(
                div()
                    .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                    .text_size(px(font::BODY))
                    .text_color(rgb(t.muted))
                    .child(format!("{numerator}/{denominator}")),
            )
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            if editable {
                this.document.configuration.input = None;
                this.document.manager.searching = false;
                this.document.tempo.input = Some(format!("{bpm:.1}"));
                this.document.tempo.select_all = true;
                this.workspace_focus.focus(window, cx);
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                this.workspace_focus.focus(window, cx);
                this.automate_tempo(bpm);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}
