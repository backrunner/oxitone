//! Structured notices: tone icon, plain-language title, readable message and the
//! stable code/path metadata, shared by diagnostics, panels and the session popover.
use crate::ui::tokens::{font, radius};
use crate::{
    app::preview::alpha,
    ui::icons::{icon, Icon},
    ui::theme::{mix, Theme},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Error,
    Warning,
    Info,
}

impl Theme {
    pub fn tone(self, tone: Tone) -> u32 {
        match tone {
            Tone::Error => self.danger,
            Tone::Warning => self.gold,
            Tone::Info => self.secondary,
        }
    }

    pub fn notice_bg(self, tone: Tone) -> u32 {
        mix(
            self.panel,
            self.tone(tone),
            if self.dark { 0.12 } else { 0.08 },
        )
    }

    /// Tinted card: icon, title, message (first `lines` lines) and metadata chips.
    pub fn notice(
        self,
        tone: Tone,
        title: impl Into<SharedString>,
        message: &str,
        lines: usize,
        meta: &[String],
    ) -> Div {
        let color = self.tone(tone);
        let mut text: Vec<&str> = message.lines().filter(|l| !l.trim().is_empty()).collect();
        let hidden = text.len().saturating_sub(lines);
        text.truncate(lines);
        let mut body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .text_size(px(font::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(self.text))
                    .child(title.into()),
            );
        for line in text {
            body = body.child(
                div()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(self.text))
                    .opacity(0.9)
                    .child(line.trim_end().to_owned()),
            );
        }
        if hidden > 0 {
            body = body.child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(self.muted))
                    .child(format!(
                        "{hidden} more line{}",
                        if hidden == 1 { "" } else { "s" }
                    )),
            );
        }
        if !meta.is_empty() {
            let mut chips = div().mt(px(3.)).flex().flex_wrap().gap(px(6.));
            for item in meta {
                chips = chips.child(self.meta_chip(item.clone()));
            }
            body = body.child(chips);
        }
        div()
            .flex()
            .items_start()
            .gap(px(10.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(radius::LG))
            .bg(rgb(self.notice_bg(tone)))
            .border_1()
            .border_color(alpha(color, 0.45))
            .child(
                div()
                    .size(px(24.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(alpha(color, 0.18))
                    .child(icon(
                        if tone == Tone::Info {
                            Icon::Info
                        } else {
                            Icon::Alert
                        },
                        color,
                    )),
            )
            .child(body)
    }

    /// Monospace chip for stable error codes and JSON paths.
    pub fn meta_chip(self, text: impl Into<SharedString>) -> Div {
        div()
            .px(px(6.))
            .py(px(1.))
            .rounded(px(radius::SM))
            .bg(alpha(self.text, if self.dark { 0.08 } else { 0.06 }))
            .font_family("Menlo")
            .text_size(px(font::CAPTION))
            .text_color(rgb(self.muted))
            .child(text.into())
    }
}

/// Plain-language heading for a stable diagnostic code; the code itself stays visible.
pub fn diagnostic_title(code: &str) -> &'static str {
    match code {
        "PreviewBuildFailed" => "Code could not be built",
        "SourceChanged" => "Source changed outside the DAW",
        "EditScopeConflict" | "EditTargetMissing" | "EditTargetAmbiguous" => {
            "Edit could not be applied to the source"
        }
        "EditNotRepresentable" => "This edit cannot be written as code",
        "DraftInvalid" | "InvalidProject" => "Project code is invalid",
        "BudgetExceeded" => "Project exceeds an engine budget",
        "ProtocolVersionUnsupported" => "Incompatible preview protocol",
        "AssetUnavailable" | "SampleFormatUnsupported" | "WavTooLarge" => "Audio file problem",
        "DeviceUnavailable" | "RealtimeFault" => "Audio engine problem",
        "PerformanceWarning" => "Performance warning",
        code if code.starts_with("Tempo") => "Tempo setting rejected",
        code if code.starts_with("Automation") => "Automation rejected",
        code if code.starts_with("Plugin") => "Plugin problem",
        code if code.starts_with("Sample") || code.starts_with("Midi") => "Project data rejected",
        code if code.starts_with("Preview") => "Preview runner problem",
        _ => "Project error",
    }
}

pub fn diagnostic_tone(code: &str) -> Tone {
    if code == "PerformanceWarning" {
        Tone::Warning
    } else {
        Tone::Error
    }
}

#[cfg(test)]
mod tests {
    use super::{diagnostic_title, diagnostic_tone, Tone};
    use crate::ui::theme::{contrast, Theme};
    use gpui::WindowAppearance;

    #[test]
    fn notices_keep_text_readable_in_every_tone() {
        for appearance in [WindowAppearance::Dark, WindowAppearance::Light] {
            let t = Theme::from_appearance(appearance);
            for tone in [Tone::Error, Tone::Warning, Tone::Info] {
                let bg = t.notice_bg(tone);
                assert!(contrast(t.text, bg) >= 4.5);
                assert!(contrast(t.muted, bg) >= 4.5);
                assert!(contrast(t.tone(tone), bg) >= 3.);
            }
        }
    }

    #[test]
    fn codes_map_to_plain_titles() {
        assert_eq!(
            diagnostic_title("PreviewBuildFailed"),
            "Code could not be built"
        );
        assert_eq!(diagnostic_title("TempoRange"), "Tempo setting rejected");
        assert_eq!(diagnostic_title("PluginHostCrashed"), "Plugin problem");
        assert_eq!(diagnostic_title("Unexpected"), "Project error");
        assert_eq!(diagnostic_tone("PerformanceWarning"), Tone::Warning);
        assert_eq!(diagnostic_tone("InvalidProject"), Tone::Error);
    }
}
