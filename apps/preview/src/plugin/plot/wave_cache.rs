//! One set of immutable source slices per oscillator in this accepted snapshot.
//! Moving the play plane changes one cycle, not the twelve ribbons or eight previews.
use super::{
    partials,
    surfaces::Surface,
    wave_paint,
    wave_source::{Shape, WaveSource},
};
use crate::{plugin::panel::window::RetainedLayer, ui::theme::Theme};
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub(crate) const STEPS: usize = 8;
type Strip = [Rc<[f32]>; STEPS];

struct Selection {
    position: f32,
    cycle: Rc<[f32]>,
    bins: Option<[f32; partials::COUNT]>,
}

struct Backdrop {
    theme: Theme,
    stacked: bool,
    surface: Entity<Surface>,
}

struct Bank {
    shape: Shape,
    strip: Option<Strip>,
    selected: Option<Selection>,
    backdrop: Option<Backdrop>,
}

impl Bank {
    fn new(shape: Shape) -> Self {
        Self {
            shape,
            strip: None,
            selected: None,
            backdrop: None,
        }
    }

    fn select(&mut self, source: &WaveSource<'_>) -> &Selection {
        let position = source.position as f32;
        if self
            .selected
            .as_ref()
            .is_none_or(|s| s.position != position)
        {
            let cycle = source.cycle(position);
            let bins = source
                .source_note()
                .is_none()
                .then(|| partials::amplitudes(&cycle));
            self.selected = Some(Selection {
                position,
                cycle: cycle.into(),
                bins,
            });
        }
        self.selected.as_ref().unwrap()
    }

    fn backdrop(
        &mut self,
        theme: Theme,
        stacked: bool,
        source: &WaveSource<'_>,
        cx: &mut App,
    ) -> &Entity<Surface> {
        if self
            .backdrop
            .as_ref()
            .is_none_or(|b| b.stacked != stacked || b.theme != theme)
        {
            let layers: Vec<_> = if stacked {
                (0..12).map(|i| source.cycle(i as f32 / 11.)).collect()
            } else {
                Vec::new()
            };
            let surface =
                cx.new(|_| Surface::new(move |at, w, _| wave_paint::table(at, &layers, theme, w)));
            self.backdrop = Some(Backdrop {
                theme,
                stacked,
                surface,
            });
        }
        &self.backdrop.as_ref().unwrap().surface
    }
}

#[derive(Default)]
pub(crate) struct Oscillators(RefCell<HashMap<String, Bank>>);

impl Oscillators {
    fn with<T>(&self, id: &str, source: &WaveSource<'_>, f: impl FnOnce(&mut Bank) -> T) -> T {
        let mut slots = self.0.borrow_mut();
        if slots.get(id).is_none_or(|bank| bank.shape != source.shape) {
            slots.insert(id.into(), Bank::new(source.shape));
        }
        f(slots.get_mut(id).unwrap())
    }

    pub(crate) fn strip(&self, id: &str, source: &WaveSource<'_>) -> Strip {
        self.with(id, source, |bank| {
            bank.strip
                .get_or_insert_with(|| {
                    std::array::from_fn(|i| source.cycle(i as f32 / (STEPS - 1) as f32).into())
                })
                .clone()
        })
    }

    pub(super) fn display(
        &self,
        id: &str,
        source: &WaveSource<'_>,
        theme: Theme,
        stacked: bool,
        retained: RetainedLayer,
        cx: &mut App,
    ) -> (Div, Option<[f32; partials::COUNT]>) {
        self.with(id, source, |bank| {
            let backdrop = bank.backdrop(theme, stacked, source, cx);
            let background = retained.view(RetainedLayer::Plot, backdrop.clone());
            let selected = bank.select(source);
            let position = selected.position;
            let cycle = selected.cycle.clone();
            let graph = div().relative().w_full().child(background).child(
                canvas(
                    |_, _, _| {},
                    move |at, _, w, _| {
                        wave_paint::selected(at, &cycle, position, stacked, theme, w)
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
            (graph, selected.bins)
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/wave_cache.rs"]
mod tests;
