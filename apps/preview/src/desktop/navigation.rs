//! Keyboard order follows the project commands, history and demo. Opening an existing
//! project still only selects a path for the trust sheet.
use super::{home::COMMANDS, Action, Desktop, Template};
use crate::app::preview::Preview;
use gpui::*;

fn move_selection(key: &str, shifted: bool, current: Option<usize>, count: usize) -> Option<usize> {
    match key {
        "home" => Some(0),
        "end" => Some(count - 1),
        "escape" => None,
        "tab" | "up" | "down" | "right" | "left" => {
            let reverse = matches!(key, "up" | "left") || (key == "tab" && shifted);
            if reverse {
                Some((current.unwrap_or(0) + count - 1) % count)
            } else {
                Some(current.map_or(0, |i| (i + 1) % count))
            }
        }
        _ => current,
    }
}

pub(super) fn navigate(
    desktop: &mut Desktop,
    event: &KeyDownEvent,
    cx: &mut Context<Preview>,
) -> Option<Action> {
    let key = &event.keystroke;
    if desktop.loading.is_some()
        || desktop.requested.is_some()
        || key.modifiers.control
        || key.modifiers.alt
    {
        return None;
    }
    if matches!(key.key.as_str(), "left" | "right")
        && matches!(
            COMMANDS.get(desktop.selection.unwrap_or(0)),
            Some(Action::New | Action::Folder)
        )
    {
        desktop.select_template(if key.key == "right" {
            Template::Empty
        } else {
            Template::Starter
        });
        cx.notify();
        return None;
    }
    if matches!(key.key.as_str(), "enter" | "space") && !event.is_held {
        let selected = desktop.selection?;
        if let Some(action) = COMMANDS.get(selected) {
            return Some(*action);
        }
        if let Some(path) = desktop.recent.get(selected - COMMANDS.len()).cloned() {
            desktop.select(Action::Open, path);
            cx.notify();
        } else {
            return Some(Action::Demo);
        }
    }
    let next = move_selection(
        key.key.as_str(),
        key.modifiers.shift,
        desktop.selection,
        COMMANDS.len() + desktop.recent.len() + 1,
    );
    if next != desktop.selection {
        desktop.selection = next;
        cx.notify();
    }
    None
}
