//! Fixed control tables and per-sample smoothing for production effects.
use oxitone_core::wire::{
    ParameterMapping as Map, ParameterSmoothing as Smooth, ParameterSpec, ParameterUnit as Unit,
};
use oxitone_graph::ParameterEvent;

#[derive(Clone, Copy)]
pub(crate) struct Control {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    unit: Unit,
    mapping: Map,
}
impl Control {
    pub const fn linear(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            id,
            label,
            min,
            max,
            default,
            unit: Unit::Normalized,
            mapping: Map::Linear,
        }
    }
    pub const fn log(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            mapping: Map::Log,
            ..Self::linear(id, label, min, max, default)
        }
    }
    pub const fn hz(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            unit: Unit::Hz,
            ..Self::log(id, label, min, max, default)
        }
    }
    pub const fn db(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            unit: Unit::Db,
            ..Self::linear(id, label, min, max, default)
        }
    }
    pub const fn seconds(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            unit: Unit::Seconds,
            ..Self::log(id, label, min, max, default)
        }
    }
    pub const fn choice(id: &'static str, label: &'static str, max: f64, default: f64) -> Self {
        Self {
            unit: Unit::Enum,
            mapping: Map::Enum,
            ..Self::linear(id, label, 0., max, default)
        }
    }
    pub const fn bipolar(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            mapping: Map::Bipolar,
            ..Self::linear(id, label, min, max, default)
        }
    }
    pub const fn beats(
        id: &'static str,
        label: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self {
            unit: Unit::Beats,
            ..Self::log(id, label, min, max, default)
        }
    }
    pub fn spec(self) -> ParameterSpec {
        crate::effects::param(
            self.id,
            self.label,
            self.unit,
            self.min,
            self.max,
            self.default,
            if self.unit == Unit::Enum {
                Smooth::None
            } else {
                Smooth::OnePole
            },
            self.mapping,
        )
    }
}
pub(crate) struct Controls<const N: usize> {
    table: &'static [Control; N],
    current: [f64; N],
    pub target: [f64; N],
    coefficient: f64,
    settled: bool,
}
impl<const N: usize> Controls<N> {
    pub fn new(table: &'static [Control; N], rate: f64) -> Self {
        let values = table.map(|p| p.default);
        Self {
            table,
            current: values,
            target: values,
            coefficient: 1. - (-1. / (0.005 * rate)).exp(),
            settled: true,
        }
    }
    pub fn snap_map(&mut self, params: &std::collections::BTreeMap<String, f64>) {
        for (id, &raw) in params {
            if raw.is_finite() {
                if let Some(i) = self.table.iter().position(|p| p.id == id) {
                    let clamped = raw.clamp(self.table[i].min, self.table[i].max);
                    let val = if self.table[i].unit == Unit::Enum {
                        clamped.round()
                    } else {
                        clamped
                    };
                    self.current[i] = val;
                    self.target[i] = val;
                }
            }
        }
        self.settled = true;
    }
    pub fn events(&mut self, events: &[ParameterEvent<'_>]) {
        for event in events {
            if let Some(i) = self.table.iter().position(|p| p.id == event.parameter_id) {
                if event.value.is_finite() {
                    let value = event.value.clamp(self.table[i].min, self.table[i].max);
                    let next_target = if self.table[i].unit == Unit::Enum {
                        value.round()
                    } else {
                        value
                    };
                    if next_target != self.target[i] {
                        self.target[i] = next_target;
                        if self.table[i].unit == Unit::Enum {
                            self.current[i] = next_target;
                        } else {
                            self.settled = false;
                        }
                    }
                }
            }
        }
    }
    #[inline(always)]
    pub fn is_settled(&self) -> bool {
        self.settled
    }
    #[inline(always)]
    pub fn current(&self) -> &[f64; N] {
        &self.current
    }
    #[inline]
    pub fn next(&mut self) -> [f64; N] {
        if self.settled {
            return self.current;
        }
        let mut all_settled = true;
        for i in 0..N {
            let delta = self.target[i] - self.current[i];
            if delta.abs() < 1e-8 || self.table[i].unit == Unit::Enum {
                self.current[i] = self.target[i];
            } else {
                self.current[i] += delta * self.coefficient;
                all_settled = false;
            }
        }
        self.settled = all_settled;
        self.current
    }
    pub fn reset(&mut self) {
        self.current = self.target;
        self.settled = true;
    }
    pub fn set_rate(&mut self, rate: f64) {
        self.coefficient = 1. - (-1. / (0.005 * rate)).exp();
        self.current = self.target;
        self.settled = true;
    }
}
