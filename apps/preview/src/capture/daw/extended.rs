//! Optional DAW capture stages run in order after the disposable project is saved.

use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Extended {
    configuration: crate::capture::daw::configuration::Smoke,
    editing: crate::capture::editing::editing::Smoke,
    workspace: crate::capture::daw::workspace::Smoke,
    windows: crate::capture::daw::windows::Smoke,
    review: crate::capture::ui_review::Smoke,
    library: crate::capture::plugins::library::Smoke,
    controls: crate::capture::plugins::controls::Smoke,
    inserts: crate::capture::mixer::inserts::Smoke,
    vst3: crate::capture::plugins::vst3::Smoke,
    export: super::audio_export::Smoke,
    track_export: super::track_export::Smoke,
    bounce: super::bounce::Smoke,
}

impl Extended {
    pub(super) fn complete(&self) -> bool {
        self.configuration.complete()
            && self.editing.complete()
            && self.workspace.complete()
            && self.windows.complete()
            && self.review.complete()
            && self.library.complete()
            && self.controls.complete()
            && self.inserts.complete()
            && self.vst3.complete()
            && self.export.complete()
            && self.track_export.complete()
            && self.bounce.complete()
    }

    pub(super) fn step(
        &mut self,
        frame: usize,
        view: &Entity<Preview>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if frame % 20 == 0 {
            let state = view.read(cx);
            eprintln!(
                "Extended editing smoke: stage {} / {} · {:?} · {:?} · {:?}",
                self.editing.stage,
                self.workspace.stage,
                state
                    .document
                    .view
                    .as_ref()
                    .map(|v| (v.revision, &v.status)),
                state.document.pending,
                state.diagnostic.as_ref().map(|d| (&d.code, &d.message))
            );
        }
        self.configuration.step(frame, view, window, cx);
        if !self.configuration.complete() {
            return;
        }
        self.editing.step(view, window, cx);
        if !self.editing.complete() {
            return;
        }
        self.workspace.step(view, window, cx);
        if !self.workspace.complete() {
            return;
        }
        self.windows.step(view, window, cx);
        if !self.windows.complete() {
            return;
        }
        self.library.step(view, window, cx);
        if !self.library.complete() {
            return;
        }
        self.controls.step(view, window, cx);
        if !self.controls.complete() {
            return;
        }
        self.inserts.step(view, window, cx);
        if !self.inserts.complete() {
            return;
        }
        self.vst3.step(view, window, cx);
        if !self.vst3.complete() {
            return;
        }
        self.review.step(view, window, cx);
        if self.review.complete() {
            self.export.step(view, window, cx);
            self.track_export.step(view, window, cx);
            self.bounce.step(view, window, cx);
        }
    }
}
