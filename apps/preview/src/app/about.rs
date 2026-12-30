//! Branded About dialog and application/help actions.
use crate::ui::tokens::font;
use crate::{app::preview::Preview, ui::icons::Icon};
use gpui::{prelude::*, *};
use std::borrow::Cow;

actions!(oxitone, [ShowAbout, ShowShortcuts, Quit]);

pub struct BrandAssets;

const BRAND_FILES: [(&str, &[u8]); 4] = [
    (
        "glass-harbor.png",
        include_bytes!(concat!(env!("OUT_DIR"), "/glass-harbor.png")),
    ),
    (
        "oxitone-mark.svg",
        include_bytes!("../../../../assets/brand/oxitone-mark.svg"),
    ),
    (
        "oxitone-logo-light.svg",
        include_bytes!("../../../../assets/brand/oxitone-logo-light.svg"),
    ),
    (
        "oxitone-logo-dark.svg",
        include_bytes!("../../../../assets/brand/oxitone-logo-dark.svg"),
    ),
];

impl AssetSource for BrandAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(BRAND_FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(BRAND_FILES.iter().map(|(name, _)| (*name).into()).collect())
    }
}

pub(crate) fn logo(t: crate::ui::theme::Theme) -> impl IntoElement {
    img(SharedString::from(if t.dark {
        "oxitone-logo-dark.svg"
    } else {
        "oxitone-logo-light.svg"
    }))
    .w(px(210.))
    .h(px(56.))
    .flex_shrink_0()
}

impl Preview {
    pub fn about_action(&mut self, _: &ShowAbout, window: &mut Window, cx: &mut Context<Self>) {
        if !self.close.open {
            self.show_shortcuts = false;
            self.open_view(
                crate::workspace::windows::navigation::View::About,
                window,
                cx,
            );
            cx.notify();
        }
    }
    pub fn help_action(&mut self, _: &ShowShortcuts, window: &mut Window, cx: &mut Context<Self>) {
        if !self.close.open {
            self.show_about = false;
            self.show_shortcuts = true;
            self.workspace_focus.focus(window, cx);
            cx.notify();
        }
    }
    pub fn quit_action(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        self.request_close(window, cx);
    }
}

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let header = div()
        .h(px(34.))
        .flex()
        .items_center()
        .justify_end()
        .px_2()
        .child(
            t.icon_button("about-close", Icon::Close, "Close")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.show_about = false;
                    this.workspace_focus.focus(window, cx);
                    cx.notify();
                })),
        );
    let links = div()
        .mt_6()
        .flex()
        .gap_2()
        .child(
            t.ghost("about-project", "Project on GitHub")
                .on_click(|_, _, cx| {
                    cx.open_url("https://github.com/backrunner/oxitone");
                }),
        )
        .child(t.ghost("about-license", "MPL 2.0").on_click(|_, _, cx| {
            cx.open_url("https://github.com/backrunner/oxitone/blob/main/LICENSE");
        }));
    let content = div()
        .px_8()
        .pb_8()
        .flex()
        .flex_col()
        .items_center()
        .child(logo(t))
        .child(
            div()
                .mt_1()
                .text_color(rgb(t.muted))
                .text_size(px(font::BODY))
                .child(format!(
                    "Version {} · {}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::ARCH
                )),
        )
        .child(links);
    div()
        .id("about-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(crate::app::preview::alpha(0, 0.4))
        .flex()
        .items_center()
        .justify_center()
        .child(
            t.dialog()
                .w(px(356.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(header)
                .child(content),
        )
}
