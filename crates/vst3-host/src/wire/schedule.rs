//! Versioned control-side preparation; not a plugin transport/seek protocol.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Schedule {
    pub schedule_version: u32,
    pub epoch: u64,
    pub latency_blocks: usize,
}
impl Schedule {
    pub fn validate(&self) -> crate::Result<()> {
        if self.schedule_version != 1 {
            return Err(crate::Error::new(
                "ProtocolVersionUnsupported",
                "unsupported VST3 schedule version",
            ));
        }
        if self.epoch > 9_007_199_254_740_991 || !(2..=16).contains(&self.latency_blocks) {
            return Err(crate::invalid("invalid VST3 schedule epoch or latency"));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/wire/schedule.rs"]
mod tests;
