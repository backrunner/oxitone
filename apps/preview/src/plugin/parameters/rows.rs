//! Keep virtual-list positions separate from source indices. The ordinary
//! unfiltered list is a range, even for a device with thousands of parameters.
use super::{DetailTab, ParameterFilter, PluginWindow};
use std::{ops::Range, rc::Rc};

#[derive(Clone)]
pub(crate) enum Rows {
    Contiguous(Range<usize>),
    Matched(Rc<[usize]>),
}

impl Rows {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Contiguous(ids) => ids.len(),
            Self::Matched(ids) => ids.len(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(super) fn source(&self, index: usize) -> usize {
        match self {
            Self::Contiguous(ids) => ids.start + index,
            Self::Matched(ids) => ids[index],
        }
    }

    pub(super) fn keeping(&self, mut accept: impl FnMut(usize) -> bool) -> Self {
        Self::Matched(
            (0..self.len())
                .map(|pos| self.source(pos))
                .filter(|&i| accept(i))
                .collect(),
        )
    }
}

impl PluginWindow {
    pub(super) fn parameter_rows(&self) -> Rows {
        let Some(details) = &self.details else {
            return Rows::Contiguous(0..0);
        };
        // Slot resolution places host mix and bypass before the descriptor.
        // Only Inspect includes those rows. The editor has a separate toolbar.
        let first = if self.tab == DetailTab::Parameters {
            0
        } else {
            details.parameters.iter().take_while(|p| p.host).count()
        };
        Rows::Contiguous(first..details.parameters.len())
    }

    pub(crate) fn visible_parameters(&self) -> Rows {
        let rows = self
            .find
            .as_ref()
            .and_then(|s| s.results.clone())
            .unwrap_or_else(|| self.parameter_rows());
        let filter = self.current_filter();
        if filter == ParameterFilter::All {
            return rows;
        }
        // Source and arming state can change during a gesture, independently
        // of text search or snapshot replacement.
        let Some(details) = &self.details else {
            return Rows::Contiguous(0..0);
        };
        rows.keeping(|i| {
            let p = &details.parameters[i];
            match filter {
                ParameterFilter::All => true,
                ParameterFilter::Source => p.explicit,
                ParameterFilter::Automated => !p.automation.is_empty(),
                ParameterFilter::Armed => p
                    .spec
                    .id
                    .parse::<u32>()
                    .is_ok_and(|id| self.recording_selection.parameters.contains(&id)),
            }
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/parameters/rows.rs"]
mod tests;
