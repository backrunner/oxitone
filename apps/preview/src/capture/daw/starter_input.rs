//! Native input for the disposable starter and concurrent editing scenarios.
use crate::{app::preview::Preview, capture::pointer, document::code::sync::minimal_edit};
use gpui::*;

/// No redraws after the final screenshot. Saving must work even without a display link.
pub(crate) async fn check_close(view: &WeakEntity<Preview>, cx: &mut AsyncApp) {
    for _ in 0..20 {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(2))
            .await;
        let pending = view.update(cx, |s, _| {
            let doc = s.document.view.as_ref().unwrap();
            eprintln!(
                "Awaiting close: {} revision {} saved {} · seen {:?}, dirty {}, pending {:?}, error {:?}",
                doc.status, doc.revision, doc.saved_revision, s.code.seen, s.code.dirty,
                s.document.pending, s.close.error.as_ref().or_else(|| s.active_diagnostic().map(|d| &d.message))
            );
            s.close.saving()
        });
        match pending {
            Err(_) => return,
            Ok(false) => break,
            Ok(true) => {}
        }
    }
    panic!("Save and close did not finish");
}

pub(super) fn text(s: &Preview, cx: &App) -> String {
    s.code.input.as_ref().unwrap().read(cx).value().to_string()
}

pub(super) fn replace(view: &Entity<Preview>, new: &str, window: &mut Window, cx: &mut App) {
    let s = view.read(cx);
    let (range, replacement) = minimal_edit(&text(s, cx), new).expect("editor text must change");
    s.code.input.clone().unwrap().update(cx, |state, cx| {
        state.replace_text_in_range(Some(range), &replacement, window, cx);
    });
    assert_eq!(text(view.read(cx), cx), new);
}

pub(super) fn locate_error(view: &Entity<Preview>, window: &mut Window, cx: &mut App) -> String {
    view.update(cx, |s, cx| {
        let doc = s.document.view.as_ref().unwrap();
        let location = doc.diagnostic.as_ref().unwrap().location.as_ref().unwrap();
        assert_eq!(Some(&location.file), doc.entry.as_ref());
        let entry = location.file.clone();
        let bad = text(s, cx);
        let caret = bad.find("!);").unwrap() + 1;
        assert!(s
            .active_diagnostic()
            .unwrap()
            .message
            .contains("src/song.ts:4:"));
        let module = doc
            .files
            .iter()
            .find(|f| f.path.ends_with("/part-1.ts"))
            .unwrap();
        s.select_code_file(module.path.clone(), cx);
        s.sync_code(window, cx);
        assert_ne!(s.code.file.as_ref(), Some(&entry));
        s.toggle_code(window, cx);
        assert!(!s.code_open());
        assert!(s.locates_code_error(&s.active_diagnostic().unwrap().message));
        s.show_code_error(window, cx);
        assert!(s.code_open());
        assert_eq!(s.code.file.as_ref(), Some(&entry));
        assert_eq!(s.code.input.as_ref().unwrap().read(cx).cursor(), caret);
        assert!(s.code_focused(window, cx));
        assert_eq!(text(s, cx), bad);
        eprintln!("Source diagnostic opened the correct tab and UTF-8 caret");
        let fixed = bad.replacen("setTempo(/* 🎵 */ !)", "setTempo(bpm)", 1);
        format!("import {{ bpm }} from \"./part-1.js\";\n{fixed}")
    })
}

pub(super) fn add_module(s: &Preview, window: &Window, cx: &App) {
    let bounds = s.code.add_bounds.get();
    assert!(s.workspace.bounds.get().size.width >= px(crate::workspace::layout::MIN_DESKTOP - 1.));
    assert_eq!(s.code.width, 960.);
    assert!(bounds.size.width > px(8.) && bounds.right() <= window.viewport_size().width);
    eprintln!("Code and browser sidebars fit the workspace");
    click(bounds.center(), window, cx);
}

pub(super) fn click(position: Point<Pixels>, window: &Window, cx: &App) {
    pointer::dispatch(
        window,
        PlatformInput::MouseDown(MouseDownEvent {
            position,
            ..Default::default()
        }),
        cx,
    );
    pointer::dispatch(
        window,
        PlatformInput::MouseUp(MouseUpEvent {
            position,
            ..Default::default()
        }),
        cx,
    );
}

pub(super) fn drag_first_note(view: &Entity<Preview>, window: &mut Window, cx: &mut App) -> f32 {
    view.update(cx, |s, cx| {
        let note = &s.pattern_site().unwrap().outputs[0].note;
        let destination = note.pitch + 3;
        let layout = s.piano_layout().unwrap();
        let at = s.piano.origin.get()
            + point(
                px(layout.x(note.start + note.duration * 0.5)),
                px(layout.y(note.pitch) + layout.key_height * 0.5),
            );
        s.piano_focus.focus(window, cx);
        assert!(s.press_note(&MouseDownEvent {
            position: at,
            ..Default::default()
        }));
        s.move_note(&MouseMoveEvent {
            position: at + point(px(0.), px(-3. * layout.key_height)),
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
        s.finish_note();
        assert!(s.document.pending.is_some());
        cx.notify();
        layout.y(destination)
    })
}
