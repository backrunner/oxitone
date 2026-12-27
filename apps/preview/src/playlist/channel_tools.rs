//! Direct entry points to a track's instrument, the browser and project tools.
use crate::{
    app::preview::{alpha, Preview},
    plugin::{appearance::Device, details::DetailTarget},
    ui::{
        icons::{icon, Icon},
        tokens::font,
    },
    workspace::windows::{manager::WindowId, navigation::View},
};
use gpui::{prelude::*, *};
use oxitone_core::wire::TrackSpec;

pub fn shortcuts(this: &Preview, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let count = this.project.as_ref().map_or(0, |p| p.snapshot.tracks.len());
    let mut row = div().flex().items_center().gap(px(3.)).w_full().child(
        div()
            .flex_1()
            .text_size(px(font::CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(t.muted))
            .child(if count == 1 {
                "1 track".into()
            } else {
                format!("{count} tracks")
            }),
    );
    for (key, id, view, glyph) in [
        (
            "quick-browser",
            WindowId::Browser,
            View::Browser,
            Icon::Folder,
        ),
        (
            "quick-patterns",
            WindowId::Patterns,
            View::Patterns,
            Icon::Arrange,
        ),
        (
            "quick-automation",
            WindowId::Automation,
            View::Automation,
            Icon::Curve,
        ),
        (
            "quick-plugins",
            WindowId::Plugins,
            View::Plugins,
            Icon::Wave,
        ),
    ] {
        if this.document.view.is_none() && matches!(view, View::Automation | View::Plugins) {
            continue;
        }
        row = row.child(
            t.icon_tool(key, glyph, view.label(), view.active(this))
                .size(px(24.))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if view.active(this) {
                        this.close_internal(id, window, cx);
                    } else {
                        this.open_view(view, window, cx);
                    }
                    cx.notify();
                })),
        );
    }
    row
}

pub fn instrument(
    track: &TrackSpec,
    tint: u32,
    this: &Preview,
    cx: &Context<Preview>,
) -> AnyElement {
    let t = this.theme;
    let tile = div()
        .size(px(30.))
        .flex_shrink_0()
        .rounded(px(8.))
        .bg(alpha(tint, if t.dark { 0.15 } else { 0.12 }))
        .flex()
        .items_center()
        .justify_center();
    let Some(owner) = track.channel_ids.first() else {
        return tile.child(icon(Icon::Arrange, t.muted)).into_any_element();
    };
    let owner = owner.clone();
    let device = Device::channel(this, &owner);
    let tooltip: SharedString = this
        .project
        .as_ref()
        .and_then(|p| p.snapshot.channels.iter().find(|c| c.id == owner))
        .map_or_else(
            || "Open instrument".into(),
            |c| {
                format!(
                    "Open {} · {}",
                    crate::mixer::model::plugin_name(&c.instrument.plugin_id),
                    c.name.as_deref().unwrap_or("Instrument")
                )
                .into()
            },
        );
    let id = format!("track-instrument-{}", track.id);
    let controls = this.document.playlist.controls.clone();
    tile.id(SharedString::from(id.clone()))
        .relative()
        .child(
            canvas(
                move |area, _, _| {
                    controls.borrow_mut().insert(id.clone(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .cursor_pointer()
        .hover(move |d| d.bg(alpha(tint, 0.28)))
        .tooltip(move |_, cx| crate::ui::controls::tip(t, tooltip.clone(), cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&owner);
            this.open_plugin(DetailTarget::Instrument(owner.clone()), cx);
            cx.stop_propagation();
            cx.notify();
        }))
        .child(device.glyph(tint, 20.))
        .into_any_element()
}
