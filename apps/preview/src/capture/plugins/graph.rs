//! Native pointer regression: a graph edit is one undoable, instance-local transaction.
use crate::{
    app::preview::Preview, capture::plugins::builtin::pointer, plugin::panel::window::PluginWindow,
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    display: super::editor_options::Smoke,
    tape: super::tape::Smoke,
    samples: super::samples::Smoke,
    pointer: Point<Pixels>,
    before: Vec<f64>,
    after: Vec<f64>,
    other_before: Vec<Option<f64>>,
    revision: u64,
    auxiliary: crate::capture::plugins::graph_aux::Smoke,
    envelope: crate::capture::plugins::envelope::Smoke,
}
impl Smoke {
    pub fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if !self
            .display
            .ready(view.read(cx), panel.read(cx), window, cx)
        {
            return false;
        }
        let instrument = panel.read(cx).target.slot().is_none();
        let id = panel
            .read(cx)
            .details
            .as_ref()
            .unwrap()
            .info
            .descriptor
            .plugin_id
            .as_str();
        if matches!(id, "oxitone.sampler" | "oxitone.drumkit") {
            return self.samples.step(view, panel, window, cx);
        }
        if id == "oxitone.tape" {
            return self.tape.step(view, panel, window, cx);
        }
        let ids: &[&str] = match id {
            "oxitone.loudness" => &["targetLufs"],
            "oxitone.oscilloscope" => &["triggerLevel"],
            "oxitone.wavetable" => &["amp.decay", "amp.sustain"],
            "oxitone.noise" => &["filter.cutoff", "filter.resonance"],
            "oxitone.filter" => &["cutoffHz", "resonance"],
            "oxitone.compressor" => &["thresholdDb", "makeupDb"],
            "oxitone.delay" => &["stereoOffset", "feedback"],
            "oxitone.reverb" => &["decaySeconds", "damping"],
            "oxitone.eq" | "oxitone.dynamic-eq" => &["band2.freqHz", "band2.gainDb"],
            _ => panic!("no interactive capture for {id}"),
        };
        let envelope = id == "oxitone.wavetable";
        let key = if ids.len() == 1 {
            format!("graph::{}", ids[0])
        } else {
            format!("graph:{}:{}", ids[0], ids[1])
        };
        let accepted = |cx: &App| {
            let owner = view.read(cx);
            let details = crate::plugin::details::resolve(
                owner.project.as_ref().unwrap(),
                &panel.read(cx).target,
            )
            .unwrap();
            ids.iter()
                .map(|&id| {
                    details
                        .parameters
                        .iter()
                        .find(|p| !p.host && p.spec.id == id)
                        .unwrap()
                        .value
                })
                .collect::<Vec<_>>()
        };
        let revision = |cx: &App| view.read(cx).document.view.as_ref().unwrap().revision;
        let other = |cx: &App| {
            let channel = &view.read(cx).project.as_ref().unwrap().snapshot.channels[1];
            let parameters = if instrument {
                &channel.instrument.parameters
            } else {
                &channel.effect_chain[0].parameters
            };
            ids.iter()
                .map(|&id| parameters.get(id).copied())
                .collect::<Vec<_>>()
        };
        match self.stage {
            0 => {
                self.before = accepted(cx);
                self.other_before = other(cx);
                self.revision = revision(cx);
                self.pointer = panel.read(cx).parameter_bounds.borrow()[&key].center();
                if matches!(
                    id,
                    "oxitone.compressor" | "oxitone.eq" | "oxitone.dynamic-eq"
                ) {
                    self.pointer += point(px(0.), px(26.));
                }
                pointer(window, self.pointer, 0, cx);
            }
            1 => {
                assert!(
                    view.read(cx).document.plugin.gesture.is_some(),
                    "graph handle must receive native pointer"
                );
                self.pointer += point(px(if id == "oxitone.delay" { 12. } else { 36. }), px(-12.));
                pointer(window, self.pointer, 1, cx);
            }
            2 => {
                let state = panel.read(cx);
                if matches!(
                    id,
                    "oxitone.eq" | "oxitone.dynamic-eq" | "oxitone.filter" | "oxitone.compressor"
                ) {
                    assert!(super::readouts::graph_values(state), "missing graph values");
                }
                if state.sections().is_some()
                    && matches!(id, "oxitone.eq" | "oxitone.dynamic-eq" | "oxitone.noise")
                {
                    assert_eq!(
                        state.section, 1,
                        "dragging the node must expose its controls"
                    );
                    eprintln!("Compact graph selection verified");
                }
                if instrument || matches!(id, "oxitone.reverb" | "oxitone.delay") {
                    let center = panel.read(cx).parameter_bounds.borrow()[&key].center();
                    assert!(
                        f32::from(center.x - self.pointer.x).abs() < 1.,
                        "The node should follow the horizontal drag"
                    );
                }
                if ids.len() == 1 {
                    let line = state.parameter_bounds.borrow()[&key];
                    assert!(
                        f32::from(line.center().y - self.pointer.y).abs() < 1.,
                        "reference line must follow vertical movement"
                    );
                }
                let details = panel.read(cx).details.as_ref().unwrap();
                for (i, id) in ids.iter().enumerate() {
                    assert!(
                        details
                            .parameters
                            .iter()
                            .find(|p| p.spec.id == *id)
                            .unwrap()
                            .value
                            > self.before[i],
                        "edited parameters project immediately"
                    );
                }
                assert_eq!(
                    revision(cx),
                    self.revision,
                    "drag must not write source yet"
                );
                pointer(window, self.pointer, 2, cx);
            }
            3 => {
                self.after = accepted(cx);
                assert!(self
                    .after
                    .iter()
                    .zip(&self.before)
                    .all(|(after, before)| after > before));
                assert_eq!(
                    revision(cx),
                    self.revision + 1,
                    "one graph edit, one revision"
                );
                assert_eq!(
                    other(cx),
                    self.other_before,
                    "graph edits stay local to the selected instance"
                );
                window.dispatch_keystroke(Keystroke::parse("cmd-z").unwrap(), cx);
            }
            4 => {
                assert_eq!(
                    accepted(cx),
                    self.before,
                    "Undo restores the entire gesture"
                );
                window.dispatch_keystroke(Keystroke::parse("cmd-shift-z").unwrap(), cx);
            }
            5 => {
                assert_eq!(accepted(cx), self.after);
                self.revision = revision(cx);
                self.pointer = panel.read(cx).parameter_bounds.borrow()[&key].center();
                pointer(window, self.pointer, 0, cx);
            }
            6 => {
                assert!(
                    view.read(cx).document.plugin.gesture.is_some(),
                    "missed node after Redo"
                );
                self.pointer += point(px(-28.), px(18.));
                pointer(window, self.pointer, 1, cx);
            }
            7 => {
                assert!(panel.read(cx).projecting(), "no graph movement to cancel");
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            }
            8 => {
                assert!(view.read(cx).document.plugin.gesture.is_none());
                assert!(!panel.read(cx).projecting());
                pointer(window, self.pointer, 2, cx);
            }
            9 => {
                assert_eq!(accepted(cx), self.after);
                assert_eq!(
                    revision(cx),
                    self.revision,
                    "Escape must discard the entire gesture"
                );
                self.pointer = panel.read(cx).parameter_bounds.borrow()[&key].center();
                pointer(window, self.pointer, 0, cx);
            }
            10 => {
                assert!(
                    view.read(cx).document.plugin.gesture.is_some(),
                    "missed node after Escape"
                );
                pointer(window, self.pointer, 2, cx);
            }
            11 => {
                assert_eq!(
                    revision(cx),
                    self.revision,
                    "click without movement must be a no-op"
                );
                crate::capture::pointer::dispatch(
                    window,
                    PlatformInput::MouseDown(MouseDownEvent {
                        position: self.pointer,
                        click_count: 2,
                        ..Default::default()
                    }),
                    cx,
                );
            }
            12 => {
                assert_eq!(
                    revision(cx),
                    self.revision + 1,
                    "reset must commit exactly once"
                );
                let details = panel.read(cx).details.as_ref().unwrap();
                for &id in ids {
                    let parameter = details.parameters.iter().find(|p| p.spec.id == id).unwrap();
                    assert_eq!(
                        parameter.value, parameter.spec.default,
                        "double click resets edited parameters"
                    );
                }
                pointer(window, self.pointer, 2, cx);
                window.dispatch_keystroke(Keystroke::parse("cmd-z").unwrap(), cx);
            }
            13 => {
                assert_eq!(accepted(cx), self.after);
                if !self.auxiliary.step(view, panel, window, cx) {
                    return false;
                }
                if envelope && !self.envelope.step(view, panel, window, cx) {
                    return false;
                }
                assert_eq!(
                    accepted(cx),
                    self.after,
                    "Alt gesture must preserve both primary axes"
                );
                view.update(cx, |s, cx| {
                    s.document_request(crate::document::wire::DocumentOperation::Save);
                    cx.notify();
                });
            }
            14 => {
                assert!(!view.read(cx).document.view.as_ref().unwrap().modified);
                eprintln!("Graph editing passed: projection, instance isolation, atomic Undo/Redo, Escape, no-op, reset and Save");
                return true;
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        false
    }
}
