//! Settings shared by silent configuration inspection and the native configuration window.
use crate::wire::Configuration;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub sample_rate: u32,
    pub block_size: usize,
    pub configuration: Option<Configuration>,
    pub parameters: BTreeMap<String, f64>,
}
impl Options {
    pub fn validate(&self) -> crate::Result<()> {
        crate::wire::processing_settings(
            self.sample_rate,
            self.block_size,
            120.,
            [4, 4],
            self.configuration.as_ref(),
            &self.parameters,
        )
    }
}

#[cfg(test)]
#[path = "../../tests/unit/wire/configuration.rs"]
mod tests;
