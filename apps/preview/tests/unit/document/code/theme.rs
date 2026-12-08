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
