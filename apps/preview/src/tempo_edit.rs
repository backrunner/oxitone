//! Static project tempo input. Automation and tempo-map edits keep their own authoring semantics.
use crate::ui_tokens::font;
use crate::{document_wire::DocumentOperation, project_edit::ProjectEdit, ui::Preview};
use gpui::{prelude::*, *};
#[derive(Default)]
pub struct TempoUi {
    pub input: Option<String>,
    pub select_all: bool,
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
        .h(px(32.))
        .px_2()
        .gap(px(6.))
        .child(
            canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .when(editing, |d| d.border_color(rgb(t.accent)))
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
                        .font(crate::theme::numeric_font(FontWeight::SEMIBOLD))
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
                    .font(crate::theme::numeric_font(FontWeight::MEDIUM))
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
                this.workspace_focus.focus(window);
            }
            cx.notify();
        }))
}
