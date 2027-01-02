//! Small Track header buttons that appear while the pointer is over their row.
use crate::{app::preview::Preview, ui::icons::Icon};
use gpui::{prelude::*, *};

pub(crate) fn button(this: &Preview, key: String, icon: Icon, tip: &'static str) -> Stateful<Div> {
    let (bounds, measure) = (this.document.playlist.controls.clone(), key.clone());
    this.theme
        .icon_button(key, icon, tip)
        .relative()
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert(measure, area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .h(px(18.))
        .opacity(0.)
        .group_hover("track-row", |s| s.opacity(1.))
}
