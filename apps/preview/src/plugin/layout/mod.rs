pub(crate) mod additive;
pub(crate) mod builtin;
pub(crate) mod drumkit;
pub(crate) mod effect;
pub(crate) mod mastering;
pub(crate) mod model;
pub(crate) mod noise;
pub(crate) mod registry;
pub(crate) mod synth;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/layout/tests.rs"]
pub(crate) mod tests;
pub(crate) mod validation;
