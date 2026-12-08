pub(crate) mod chain;
pub(crate) mod editing;
pub(crate) mod inserts;
pub(crate) mod inspector;
pub(crate) mod model;
pub(crate) mod routing;
pub(crate) mod strip;

pub(crate) use editing::{actions, automation, control, edit, plugin_drop};
pub(crate) use inspector::flow;
pub(crate) use strip::{board as view, header, knob, meter};
