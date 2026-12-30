//! A gesture changes just a few displayed numbers. Preserve the accepted values
//! independently of the source's potentially large sampler or oscillator state.
use super::window::PluginWindow;
use crate::{
    app::preview::Preview,
    plugin::{
        details::ParameterDetail,
        edit::Change,
        plot::{dispatch, instruments::sample},
    },
};
use std::sync::Arc;

struct Original {
    index: usize,
    value: f64,
    explicit: bool,
}

#[derive(Default)]
pub(super) struct Projection(Vec<Original>);

impl Projection {
    pub(super) fn active(&self) -> bool {
        !self.0.is_empty()
    }

    /// Always called against the same accepted details. A new project discards
    /// the whole projection along with the old parameter indices.
    fn restore(&mut self, parameters: &mut [ParameterDetail]) {
        for original in self.0.drain(..).rev() {
            let p = &mut parameters[original.index];
            p.value = original.value;
            p.explicit = original.explicit;
        }
    }

    fn apply(&mut self, parameters: &mut [ParameterDetail], identity: &str, changes: &[Change]) {
        for change in changes.iter().filter(|c| c.identity == identity) {
            if let Some((index, p)) = parameters
                .iter_mut()
                .enumerate()
                .find(|(_, p)| p.host == change.host && p.spec.id == change.parameter)
            {
                self.0.push(Original {
                    index,
                    value: p.value,
                    explicit: p.explicit,
                });
                p.value = change.value;
                p.explicit = true;
            }
        }
    }
}

impl PluginWindow {
    pub(crate) fn projecting(&self) -> bool {
        self.projection.active()
    }

    pub(super) fn project_edit(&mut self, owner: &Preview) {
        let Some(details) = &mut self.details else {
            self.plots = Arc::new(Vec::new());
            return;
        };
        let edit = &owner.document.plugin;
        self.projection.restore(&mut details.parameters);
        // The sample timeline stays still while a handle moves.
        let axis = edit.gesture.as_ref().and_then(|_| sample::axis(details));
        if edit.gesture.is_some() || owner.presentation_active() {
            self.projection
                .apply(&mut details.parameters, &self.identity, edit.changes());
        }
        self.plots = Arc::new(dispatch::projected(details, &self.project, axis));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/projection.rs"]
mod tests;
