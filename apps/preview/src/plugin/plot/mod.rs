pub(crate) mod dispatch;
pub(crate) mod effects;
pub(crate) mod envelope;
pub(crate) mod graph;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/instrument.rs"]
pub(crate) mod instrument_tests;
pub(crate) mod instruments;
pub(crate) mod response_view;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/tests.rs"]
pub(crate) mod tests;
pub(crate) mod view;
pub(crate) mod visuals;
pub(crate) mod wave_view;
