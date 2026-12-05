//! Bridges the Oxitone palette into gpui-component's editor theme and registers the
//! TypeScript grammar. Only TypeScript is compiled in; other grammars stay disabled.
use crate::ui::theme::{mix, Theme};
use gpui::{px, rgb, App, Hsla};
use gpui_component::{
    highlighter::{HighlightTheme, LanguageConfig, LanguageRegistry},
    Theme as UiTheme, ThemeMode,
};
use serde_json::json;
use std::sync::Arc;

pub const LANGUAGE: &str = "typescript";
pub const MONO_FONT: &str = "Menlo";

/// Register TypeScript with the official highlight queries (JavaScript base first,
/// then the TypeScript additions, as tree-sitter-typescript composes them).
pub fn register_language() {
    let highlights = format!(
        "{}\n{}",
        tree_sitter_javascript::HIGHLIGHT_QUERY,
        tree_sitter_typescript::HIGHLIGHTS_QUERY
    );
    let config = LanguageConfig::new(
        LANGUAGE,
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        vec![],
        &highlights,
        "",
        tree_sitter_typescript::LOCALS_QUERY,
    );
    LanguageRegistry::singleton().register(LANGUAGE, &config);
}

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

fn hexa(color: u32, alpha: f32) -> String {
    format!(
        "#{color:06x}{:02x}",
        (alpha.clamp(0., 1.) * 255.).round() as u8
    )
}

fn hsla(color: u32, alpha: f32) -> Hsla {
    let mut value: Hsla = rgb(color).into();
    value.a = alpha;
    value
}

/// Editor background, slightly recessed from panels so code reads as content.
pub fn editor_background(t: Theme) -> u32 {
    if t.dark {
        mix(t.bg, t.panel, 0.5)
    } else {
        t.raised
    }
}

fn syntax_palette(t: Theme) -> [u32; 11] {
    if t.dark {
        [
            0xc4a7ff, 0x9ccc65, 0xf59f5c, 0x7c8494, 0x6db3f2, 0x69c7b8, 0xa9c5e8, 0xf08ba6,
            0xf0b357, 0x95c8e8, 0x959ca8,
        ]
    } else {
        [
            0x7c3aed, 0x3f7f1f, 0xb4530a, 0x6b7280, 0x1f6fbf, 0x0e7a68, 0x1c4e80, 0xb83a5e,
            0x9a5b00, 0x475569, 0x536072,
        ]
    }
}

fn highlight(t: Theme) -> HighlightTheme {
    let p = syntax_palette(t);
    let [keyword, string, number, comment, function, kind, property, special, constant, operator, punctuation] =
        p.map(hex);
    let style = |color: &str| json!({ "color": color });
    let value = json!({
        "name": "Oxitone",
        "appearance": if t.dark { "dark" } else { "light" },
        "style": {
            "editor.background": hex(editor_background(t)),
            "editor.foreground": hex(t.text),
            "editor.active_line.background": hexa(t.text, if t.dark { 0.045 } else { 0.04 }),
            "editor.line_number": hexa(t.muted, 0.7),
            "editor.active_line_number": hex(t.text),
            "syntax": {
                "attribute": style(&constant),
                "boolean": style(&number),
                "comment": { "color": comment, "font_style": "italic" },
                "comment.doc": { "color": comment, "font_style": "italic" },
                "constant": style(&constant),
                "constructor": style(&kind),
                "embedded": style(&hex(t.text)),
                "function": style(&function),
                "keyword": style(&keyword),
                "label": style(&special),
                "number": style(&number),
                "operator": style(&operator),
                "property": style(&property),
                "punctuation": style(&punctuation),
                "punctuation.bracket": style(&punctuation),
                "punctuation.delimiter": style(&punctuation),
                "punctuation.special": style(&keyword),
                "string": style(&string),
                "string.escape": style(&constant),
                "string.regex": style(&special),
                "string.special": style(&special),
                "tag": style(&kind),
                "type": style(&kind),
                "variable": style(&hex(t.text)),
                "variable.special": style(&special),
            }
        }
    });
    serde_json::from_value(value).expect("editor highlight theme")
}

/// Apply the current appearance to gpui-component's global theme.
pub fn apply(t: Theme, cx: &mut App) {
    let ui = UiTheme::global_mut(cx);
    ui.mode = if t.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    ui.font_family = crate::ui::theme::UI_FONT.into();
    ui.mono_font_family = MONO_FONT.into();
    ui.mono_font_size = px(12.5);
    ui.radius = px(6.);
    ui.shadow = true;
    let c = &mut ui.colors;
    c.background = rgb(editor_background(t)).into();
    c.foreground = rgb(t.text).into();
    c.border = rgb(t.border).into();
    c.input = rgb(t.border_strong).into();
    c.ring = hsla(t.accent, 0.6);
    c.caret = rgb(t.accent).into();
    c.selection = hsla(t.accent, if t.dark { 0.3 } else { 0.22 });
    c.muted = rgb(t.button).into();
    c.muted_foreground = rgb(t.muted).into();
    c.accent = rgb(t.button_hover).into();
    c.accent_foreground = rgb(t.text).into();
    c.popover = rgb(t.raised).into();
    c.popover_foreground = rgb(t.text).into();
    c.primary = rgb(t.accent).into();
    c.primary_foreground = rgb(t.on_accent).into();
    c.danger = rgb(t.danger).into();
    c.scrollbar = hsla(0, 0.);
    c.scrollbar_thumb = hsla(t.muted, 0.45);
    c.scrollbar_thumb_hover = hsla(t.muted, 0.7);
    ui.highlight_theme = Arc::new(highlight(t));
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::WindowAppearance;

    #[test]
    fn highlight_themes_parse_for_both_appearances() {
        for appearance in [WindowAppearance::Dark, WindowAppearance::Light] {
            let t = Theme::from_appearance(appearance);
            let theme = highlight(t);
            assert!(theme.style.editor_background.is_some());
            assert!(theme.style.syntax.keyword.is_some());
            for color in syntax_palette(t) {
                let ratio = crate::ui::theme::contrast(color, editor_background(t));
                assert!(ratio >= 4.5, "{color:06x}: {ratio:.2}");
            }
        }
    }
}
