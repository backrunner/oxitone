use crate::app::preview::{alpha, Preview};
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let mut panel = t
        .dialog()
        .w(px(600.))
        .p_5()
        .flex()
        .flex_col()
        .gap_3()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(t.dialog_title("Keyboard & gestures"))
                .child(
                    t.icon_button(
                        "close-shortcuts",
                        crate::ui::icons::Icon::Close,
                        "Close · Esc",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_shortcuts = false;
                        cx.notify();
                    })),
                ),
        );
    let desktop = [
        ("⌘ N / ⇧ ⌘ N", "New .oxi file / TypeScript folder"),
        ("⌘ O", "Open a file or project folder"),
    ];
    let home = [
        (
            "↑ / ↓ · Tab / Shift Tab",
            "Select a command, recent project or demo",
        ),
        (
            "← / → on a new project",
            "Start with four notes / an empty arrangement",
        ),
        ("Home / End", "Select the first command / demo"),
        ("Return / Space", "Run the selected command"),
        ("Escape", "Clear selection or cancel opening a project"),
    ];
    let project = [
        (
            "Click overview / drag",
            "Locate a beat / scroll the arrangement",
        ),
        ("Track device icon", "Open the instrument"),
        ("Click timeline / piano ruler", "Set cue position"),
        ("Double-click / ⌥ click", "Play from pointer position"),
        ("⌘ K", "Command palette: commands, tracks and plugins"),
        ("Space", "Play / pause"),
        ("Enter", "Replay from the cue"),
        ("Shift Space / Stop", "Stop and return to cue"),
        ("⌥ ← / →", "Move one beat · add Shift for one bar"),
        ("⌘ Home / End", "Project start / end"),
        ("[ / ]", "Previous / next marker"),
        ("L", "Toggle loop"),
        ("Scroll / Shift scroll", "Browse vertically / horizontally"),
        (
            "⌘ scroll / ⌘ Shift scroll",
            "Zoom time / zoom piano key height",
        ),
        ("Middle drag / ⌘ ⌥ drag", "Pan piano roll"),
    ];
    for (key, action) in desktop
        .into_iter()
        .filter(|_| this.desktop.is_some())
        .chain(
            if this.desktop.is_some() && this.document.view.is_none() {
                home.as_slice()
            } else {
                project.as_slice()
            }
            .iter()
            .copied(),
        )
    {
        panel = panel.child(
            div()
                .flex()
                .gap_4()
                .text_size(px(font::SMALL))
                .child(
                    div()
                        .w(px(205.))
                        .flex_shrink_0()
                        .text_color(rgb(t.accent))
                        .child(key),
                )
                .child(div().flex_1().child(action)),
        );
    }
    if this.document.view.is_some() {
        panel = panel.child(
            div()
                .pt_2()
                .border_t_1()
                .border_color(rgb(t.border))
                .child(t.label("PIANO, ARRANGEMENT & AUTOMATION")),
        );
        for (key, action) in [
            ("P / B / E", "Draw / paint / select notes or clips"),
            ("⌘ C / X / V", "Copy / cut / paste at the editor cursor"),
            ("⌘ Shift V", "Paste at the original position"),
            (
                "Draw drag / Shift draw drag",
                "Place note / draw note length",
            ),
            ("F5 / F7 / F9", "Arrange / full piano roll / full mixer"),
            (
                "⌘ click / drag · ⌘ A",
                "Toggle item / box selection · select all",
            ),
            (
                "Shift drag · ⌘ D",
                "Copy notes · duplicate selection after itself",
            ),
            (
                "Arrows · Shift arrows",
                "Move notes · octave / change duration",
            ),
            (
                "Q · Delete · Right-click",
                "Quantize · remove selected notes · erase",
            ),
            (
                "Magnet / ⌥ during note drag",
                "Toggle grid snap or temporarily release it",
            ),
            (
                "⌥ drag curve segment",
                "Bend a curve · Shift for fine point movement",
            ),
            ("Escape · ⌘ Z / Shift Z", "Cancel gesture · undo / redo"),
            ("⌘ S · ⌘ E", "Save project · open / close the code editor"),
            ("⇧ ⌘ E", "Focus project files in the code editor"),
            ("⌘ P", "Find a file in Code"),
            ("⇧ ⌘ S", "Save a copy of this draft as .oxi"),
            (
                "Playlist: Shift drag / ⌘ D",
                "Copy clips / repeat selection after its end",
            ),
            (
                "Playlist: edge / M / Delete",
                "Change duration / toggle / remove",
            ),
            (
                "Playlist: arrows / Shift ← →",
                "Move selection / change duration",
            ),
            (
                "Browser: drag audio",
                "Drop onto a lane or a plugin sample slot",
            ),
            (
                "Mixer: drag / Shift drag",
                "Adjust level or pan / fine adjustment",
            ),
            ("Track: M / S", "Mute or solo the selected track"),
            ("Mixer: double-click", "Reset level to 0 dB or center pan"),
        ] {
            panel = panel.child(
                div()
                    .flex()
                    .gap_4()
                    .text_size(px(font::SMALL))
                    .child(
                        div()
                            .w(px(205.))
                            .flex_shrink_0()
                            .text_color(rgb(t.accent))
                            .child(key),
                    )
                    .child(div().flex_1().child(action)),
            );
        }
    }
    let footer = if this.desktop.is_some() && this.document.view.is_none() {
        "You can also drop a project here. Opening existing code requires confirmation."
    } else {
        "⌥ = Option / Alt · ⌘ = Command / Ctrl. Playback keys also work in plugin windows. Locating outside a loop turns it off."
    };
    panel = panel.child(
        div()
            .pt_3()
            .border_t_1()
            .border_color(rgb(t.border))
            .text_size(px(font::CAPTION))
            .text_color(rgb(t.muted))
            .child(footer),
    );
    let panel = panel
        .id("shortcut-list")
        .max_h(relative(0.9))
        .overflow_y_scroll();
    div()
        .id("shortcuts-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(alpha(0, 0.4))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.show_shortcuts = false;
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(panel)
}
