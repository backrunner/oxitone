//! Compile physical-range insert links. No name lookups on the insert path.
use super::InsertNode;
use oxitone_core::{
    wire::{ParameterSpec, ParameterUnit},
    OxitoneError,
};
use oxitone_graph::{ParameterEvent, PluginInstance};

pub(crate) struct Binding {
    source: String,
    initial: Option<f64>,
    slot: usize,
    index: usize,
    from: f64,
    to: f64,
}

pub(crate) fn compile(
    instrument: &dyn PluginInstance,
    specs: &[ParameterSpec],
    inserts: &[InsertNode],
) -> Result<Vec<Binding>, OxitoneError> {
    let invalid = || OxitoneError::new("InvalidProject", "Invalid channel insert parameter link");
    let mut bindings: Vec<Binding> = Vec::new();
    for link in instrument.insert_links() {
        let insert = inserts.get(link.slot).ok_or_else(invalid)?;
        let (index, target) = insert
            .specs
            .iter()
            .enumerate()
            .find(|(_, p)| p.id == link.parameter)
            .ok_or_else(invalid)?;
        if bindings.len() >= 16
            || insert.passthrough
            || bindings
                .iter()
                .any(|b| b.slot == link.slot && b.index == index)
            || !specs
                .iter()
                .any(|s| s.id == link.source && s.min == 0. && s.max == 1.)
            || !(0.0..=1.0).contains(&link.initial)
            || target.automation == Some(false)
            || matches!(target.unit, ParameterUnit::Enum | ParameterUnit::Beats)
            || insert
                .beat_params
                .iter()
                .any(|b| b.active && b.seconds_index == index)
            || ![link.from, link.to]
                .iter()
                .all(|v| (target.min..=target.max).contains(v))
        {
            return Err(invalid());
        }
        bindings.push(Binding {
            source: link.source,
            initial: Some(link.initial),
            slot: link.slot,
            index,
            from: link.from,
            to: link.to,
        });
    }
    Ok(bindings)
}

impl Binding {
    pub fn stage(&mut self, inserts: &mut [InsertNode], events: &[ParameterEvent<'_>]) {
        let first = self.initial.take();
        let value = events
            .iter()
            .rev()
            .find(|e| e.parameter_id == self.source)
            .map(|e| e.value)
            .or(first);
        if let Some(value) = value {
            let t = value.clamp(0., 1.);
            inserts[self.slot]
                .staged
                .set(self.index, self.from * (1. - t) + self.to * t);
        }
    }
}
