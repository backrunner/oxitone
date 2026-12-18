//! Display order follows the source regions, never the spelling of a resource ID.
//! Different pads can deliberately share one document assignment.
use super::{
    appearance::Device, details::PluginDetails, panel::window::PluginWindow, plot::dispatch::Region,
};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub key: String,
    pub title: String,
    pub color: usize,
    pub uses: usize,
}

impl Slot {
    pub fn describe(&self) -> String {
        if self.uses > 1 {
            format!(
                "{} · Changes apply to {} linked zones",
                self.title, self.uses
            )
        } else {
            self.title.clone()
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Keyboard {
    pub first: u8,
    pub last: u8,
    pub slots: Vec<Slot>,
    /// One entry per drawn rectangle. Repeated assignments share a control.
    pub assignment: Vec<usize>,
}

impl Keyboard {
    pub fn new(first: u8, last: u8) -> Self {
        Self {
            first,
            last,
            slots: Vec::new(),
            assignment: Vec::new(),
        }
    }

    pub fn bind(mut self, details: &PluginDetails, regions: &[Region]) -> Self {
        let Some(zones) = details
            .state
            .as_ref()
            .and_then(|s| s.get("regions")?.as_array())
        else {
            return self;
        };
        if zones.len() != regions.len() || zones.is_empty() {
            return self;
        }
        let mut ids = HashMap::new();
        for (zone, region) in zones.iter().zip(regions) {
            let Some(key) = zone["resource"].as_str() else {
                return Self::new(self.first, self.last);
            };
            let index = *ids.entry(key).or_insert_with(|| {
                self.slots.push(Slot {
                    key: key.to_owned(),
                    title: region.label.clone(),
                    color: region.color,
                    uses: 0,
                });
                self.slots.len() - 1
            });
            self.slots[index].uses += 1;
            self.assignment.push(index);
        }
        // Keep any additional declared assignments reachable even when unused.
        for (key, _) in &details.resources {
            if !ids.contains_key(key.as_str()) {
                self.slots.push(Slot {
                    key: key.clone(),
                    title: key.clone(),
                    color: 0,
                    uses: 0,
                });
            }
        }
        self
    }
}

impl PluginWindow {
    pub(crate) fn sample_bank(&self) -> Option<&Keyboard> {
        if !matches!(self.device, Device::Sample | Device::Pads) {
            return None;
        }
        self.plots
            .first()?
            .keyboard
            .as_deref()
            .filter(|m| !m.slots.is_empty())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BankPage {
    pub start: usize,
    pub end: usize,
    pub number: usize,
    pub pages: usize,
    pub size: usize,
}

impl BankPage {
    pub fn new(width: f32, count: usize, anchor: usize) -> Self {
        let available = width - 24.;
        let cell = 128.;
        let mut size = (available / cell).floor() as usize;
        if count > size {
            size = (((available - 98.) / cell).floor() as usize).max(1);
        }
        size = size.max(1);
        let number = anchor.min(count.saturating_sub(1)) / size;
        let start = number * size;
        Self {
            start,
            end: (start + size).min(count),
            number,
            pages: count.div_ceil(size),
            size,
        }
    }

    pub fn adjacent(self, next: bool) -> usize {
        let pages = self.pages.max(1);
        let delta = if next { 1 } else { pages - 1 };
        ((self.number + delta) % pages) * self.size
    }
}

#[cfg(test)]
#[path = "../../tests/unit/plugin/sample_map.rs"]
mod tests;
