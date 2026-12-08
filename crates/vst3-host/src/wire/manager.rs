//! Control-only lifecycle capacity and immutable audio format.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagerOptions {
    pub manager_version: u32,
    pub sample_rate: u32,
    pub block_size: usize,
    pub capacity: usize,
}
impl ManagerOptions {
    pub fn validate(&self) -> crate::Result<()> {
        if self.manager_version != 1 {
            return Err(crate::Error::new(
                "ProtocolVersionUnsupported",
                "unsupported VST3 manager version",
            ));
        }
        if !(8000..=192000).contains(&self.sample_rate)
            || !(16..=4096).contains(&self.block_size)
            || !(2..=16).contains(&self.capacity)
        {
            return Err(crate::invalid("invalid VST3 manager format or capacity"));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/wire/manager.rs"]
mod tests;
