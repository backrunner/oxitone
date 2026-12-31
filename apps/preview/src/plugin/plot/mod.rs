mod companion;
mod deck;
pub(crate) mod dispatch;
pub(crate) mod drawn_lfo;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/effects.rs"]
mod effect_tests;
pub(crate) mod effects;
pub(crate) mod envelope;
pub(crate) mod graph;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/instrument.rs"]
pub(crate) mod instrument_tests;
pub(crate) mod instruments;
mod navigation;
mod partials;
pub(crate) mod reel_motion;
pub(crate) mod response_view;
pub(crate) mod signal;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/space.rs"]
mod space_tests;
pub(crate) mod surfaces;
pub(crate) mod sweep;
mod tape;
#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/tests.rs"]
pub(crate) mod tests;
pub(crate) mod view;
pub(crate) mod visuals;
pub(crate) mod wave_cache;
mod wave_paint;
pub(crate) mod wave_source;
pub(crate) mod wave_view;
