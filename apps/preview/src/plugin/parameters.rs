//! The source inspector and dense generic devices share a searchable virtual list.
//! An authored layout always wins, regardless of the number of bindings.
mod dense;
mod inspect;
mod rows;
pub(crate) mod search;

use crate::{
    plugin::{
        appearance::Device,
        panel::window::{DetailTab, ParameterFilter, PluginWindow},
        scroll,
    },
    ui::{icons::Icon, tokens::font},
};
use gpui::{prelude::*, *};

impl PluginWindow {
    pub(crate) fn parameter_list(&self) -> bool {
        if self.tab == DetailTab::Parameters {
            return true;
        }
        if self.tab != DetailTab::Panel || self.device != Device::External {
            return false;
        }
        let Some(details) = &self.details else {
            return false;
        };
        let desc = &details.info.descriptor;
        desc.parameters.len() > 32
            && !self
                .project
                .panels
                .layouts
                .contains_key(&(desc.plugin_id.clone(), desc.plugin_version.clone()))
    }

    /// Keep the first visible parameter on screen as columns and row height change.
    pub(crate) fn resize_parameters(&self, width: f32) {
        let y = self.scroll.offset().y;
        if self.width == width || y == px(0.) || !self.parameter_list() {
            return;
        }
        let offset = if self.tab == DetailTab::Parameters {
            let layout = crate::ui::parameter_view::Layout::new(self.parameter_specs, width);
            y * (layout.height() / inspect::height(self))
        } else {
            let before = dense::columns(self.width);
            let after = dense::columns(width);
            if before == after {
                return;
            }
            let h = dense::height(self);
            let first = (-f32::from(y) / h).floor() as usize * before;
            px(-((first / after) as f32) * h)
        };
        self.scroll.set_offset(point(px(0.), offset));
    }

    pub(crate) fn arming_rows(&self) -> bool {
        self.tab == DetailTab::Panel
            && self.recording_selection.expanded
            && self.recording.is_none()
            && self.parameter_list()
    }

    fn current_filter(&self) -> ParameterFilter {
        if self.filter == ParameterFilter::Armed && !self.arming_rows() {
            ParameterFilter::All
        } else {
            self.filter
        }
    }
}

fn header(this: &PluginWindow, count: usize, cx: &Context<PluginWindow>) -> Div {
    let t = this.theme;
    let mut bar = div()
        .flex()
        .items_center()
        .px_2()
        .py_1()
        .gap_1()
        .flex_shrink_0()
        .text_size(px(font::SMALL));
    for (filter, label) in [
        (ParameterFilter::All, "All"),
        (ParameterFilter::Source, "In source"),
        (ParameterFilter::Automated, "Automated"),
        (ParameterFilter::Armed, "Armed"),
    ] {
        if filter == ParameterFilter::Armed && !this.arming_rows() {
            continue;
        }
        bar = bar.child(
            t.tool(label, label, this.current_filter() == filter)
                .relative()
                .child(crate::plugin::controls::input::marker(
                    this,
                    format!("filter:{label}"),
                ))
                .px_1()
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.filter = filter;
                    this.scroll.set_offset(Point::default());
                    this.focus(w, cx);
                    cx.notify();
                })),
        );
    }
    bar.child(div().flex_1())
        .child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(count.to_string()),
        )
        .when(this.tab == DetailTab::Parameters, |d| {
            d.child(
                t.tool("parameter-specs", "Specs", this.parameter_specs)
                    .relative()
                    .child(crate::plugin::controls::input::marker(
                        this,
                        "filter:specs".into(),
                    ))
                    .px_1()
                    .on_click(cx.listener(|this, _, w, cx| {
                        let before = inspect::height(this);
                        this.parameter_specs = !this.parameter_specs;
                        this.scroll.set_offset(point(
                            px(0.),
                            this.scroll.offset().y * (inspect::height(this) / before),
                        ));
                        this.focus(w, cx);
                        cx.notify();
                    })),
            )
        })
        .child(
            t.icon_tool(
                "find-parameter",
                Icon::Search,
                "Find parameter · ⌘F",
                this.find.is_some(),
            )
            .on_click(cx.listener(|this, _, w, cx| this.find_parameters(w, cx))),
        )
}

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let inspected = this.tab == DetailTab::Parameters;
    let mut body = div().flex_1().min_h_0().flex().flex_col();
    if !inspected {
        body = body.children(dense::actions(this, cx));
    }
    let indices = this.visible_parameters();
    body = body
        .child(header(this, indices.len(), cx))
        .children(search::bar(this, cx));
    if indices.is_empty() {
        let message = if this.find.as_ref().is_some_and(|s| s.results.is_some()) {
            "No matching parameters"
        } else {
            match this.current_filter() {
                ParameterFilter::Armed => "No parameters armed",
                ParameterFilter::Source => "No explicit parameter values",
                ParameterFilter::Automated => "No parameter automation",
                ParameterFilter::All => "No parameters available",
            }
        };
        return body.child(div().p_4().text_center().child(this.theme.label(message)));
    }
    let columns = if inspected {
        1
    } else {
        dense::columns(this.width)
    };
    let height = if inspected {
        inspect::height(this)
    } else {
        dense::height(this)
    };
    let count = indices.len().div_ceil(columns);
    let list = uniform_list(
        "plugin-parameters",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            let mut rows = Vec::with_capacity(range.len());
            for line in range {
                let mut row = div()
                    .h(px(height))
                    .w_full()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(rgb(this.theme.border))
                    .when(inspected, |d| d.px_3());
                let start = line * columns;
                for pos in start..(start + columns).min(indices.len()) {
                    let i = indices.source(pos);
                    let Some(p) = this.details.as_ref().and_then(|d| d.parameters.get(i)) else {
                        continue;
                    };
                    row = row.child(if inspected {
                        inspect::row(this, p, cx)
                    } else {
                        dense::cell(this, p, columns, cx)
                    });
                }
                rows.push(row);
            }
            rows
        }),
    )
    .track_scroll(&this.list_scroll)
    .flex_1()
    .min_h_0()
    .w_full();
    body.child(
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .flex()
            .child(list)
            .child(scroll::view(this, cx)),
    )
}
