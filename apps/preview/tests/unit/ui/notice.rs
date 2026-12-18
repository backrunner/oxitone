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
    assert_eq!(diagnostic_title("Underrun"), "Audio buffer underrun");
    assert_eq!(diagnostic_tone("Underrun"), Tone::Warning);
    assert_eq!(diagnostic_tone("RealtimeFault"), Tone::Error);
    assert_eq!(diagnostic_tone("InvalidProject"), Tone::Error);
}
