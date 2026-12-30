//! GPUI can retain a view's display list, including tessellation and text. Keep
//! live signals and pointer targets outside it, in the chart's coordinate space.
use super::{
    dispatch::Plot,
    graph::{monitor, paint},
};
use crate::{
    plugin::panel::window::{PluginWindow, RetainedLayer},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, sync::Arc};

type Paint = dyn Fn(Bounds<Pixels>, &mut Window, &mut App);

pub(super) struct Surface(Rc<Paint>);

impl Surface {
    pub(super) fn new(draw: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static) -> Self {
        Self(Rc::new(draw))
    }

    fn view(&self) -> impl IntoElement {
        let draw = self.0.clone();
        canvas(|_, _, _| {}, move |at, _, w, cx| draw(at, w, cx)).size_full()
    }
}

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.view()
    }
}

struct Chart {
    index: usize,
    data: Arc<Vec<Plot>>,
    theme: Theme,
    right: f32,
    surface: Entity<Surface>,
}

#[derive(Default)]
pub(crate) struct Charts(RefCell<Vec<Chart>>);

impl Charts {
    fn response(
        &self,
        panel: &PluginWindow,
        index: usize,
        theme: Theme,
        right: f32,
        cx: &mut App,
    ) -> AnyElement {
        let draw = || {
            let data = panel.plots.clone();
            Surface::new(move |at, w, cx| paint::plot(&data[index], at, theme, right, w, cx))
        };
        // A drag generates a new curve per movement. Avoid creating short-lived
        // entities and retain the last accepted curve until the gesture ends.
        if panel.projecting() || panel.retained == RetainedLayer::Panel {
            return draw().view().into_any_element();
        }
        let mut charts = self.0.borrow_mut();
        if let Some(chart) = charts.iter().find(|chart| {
            chart.index == index
                && Arc::ptr_eq(&chart.data, &panel.plots)
                && chart.theme == theme
                && chart.right == right
        }) {
            return panel
                .retained
                .view(RetainedLayer::Plot, chart.surface.clone());
        }
        charts.retain(|chart| chart.index != index);
        let surface = cx.new(|_| draw());
        charts.push(Chart {
            index,
            data: panel.plots.clone(),
            theme,
            right,
            surface: surface.clone(),
        });
        panel.retained.view(RetainedLayer::Plot, surface)
    }
}

pub(super) fn chart(
    panel: &PluginWindow,
    index: usize,
    meter: bool,
    theme: Theme,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let right = if meter { 40. } else { 18. };
    let output = panel.monitor.curve.as_ref().filter(|_| meter);
    div()
        .relative()
        .size_full()
        .when_some(output, |d, curve| {
            let curve = curve.clone();
            d.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, w, cx| {
                        w.with_content_mask(Some(ContentMask { bounds }), |w| {
                            monitor::paint(&curve, paint::area_in(bounds, right), theme, w, cx);
                        });
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
        })
        .child(panel.charts.response(panel, index, theme, right, cx))
        .when_some(panel.sweep, |d, sweep| {
            let data = panel.plots.clone();
            d.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, w, _| {
                        super::sweep::paint(
                            &data[index],
                            sweep,
                            paint::area_in(bounds, right),
                            theme,
                            w,
                        );
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
        })
}
