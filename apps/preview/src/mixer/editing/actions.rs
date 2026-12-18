//! Keyboard navigation selects a scope and reveals its strip; musical values stay read-only.
use crate::{app::preview::Preview, mixer::model as mixer_model};
use gpui::*;

pub fn scroll_details(scroll: &ScrollHandle, key: &str) -> bool {
    let delta = match key {
        "up" => 32.,
        "down" => -32.,
        "pageup" => f32::from(scroll.bounds().size.height),
        "pagedown" => -f32::from(scroll.bounds().size.height),
        "home" => f32::from(scroll.max_offset().y),
        "end" => -f32::from(scroll.max_offset().y),
        _ => return false,
    };
    scroll.set_offset(point(
        px(0.),
        (scroll.offset().y + px(delta)).clamp(-scroll.max_offset().y, px(0.)),
    ));
    true
}

impl Preview {
    pub fn mixer_key(&mut self, key: &str) -> bool {
        if self.project.is_none() {
            return false;
        }
        let mut strips = self.ordered_strips();
        strips.sort_by_key(|s| s.id != "mix_master");
        let current = strips
            .iter()
            .position(|s| s.id == self.selected_scope)
            .unwrap_or(0);
        let next = match key {
            "left" => current.saturating_sub(1),
            "right" => (current + 1).min(strips.len() - 1),
            "home" => 0,
            "end" => strips.len() - 1,
            "up" | "down" | "pageup" | "pagedown" => {
                let scroll = &self.workspace.mixer;
                let delta = match key {
                    "up" => 28.,
                    "down" => -28.,
                    "pageup" => 160.,
                    _ => -160.,
                };
                scroll.set_offset(point(
                    scroll.offset().x,
                    (scroll.offset().y + px(delta)).clamp(-scroll.max_offset().y, px(0.)),
                ));
                return true;
            }
            _ => return false,
        };
        let id = strips[next].id.clone();
        self.select_mixer(&id);
        true
    }

    pub fn select_mixer(&mut self, id: &str) {
        self.document.playlist.focused = false;
        let ids: Vec<String> = self
            .ordered_strips()
            .iter()
            .filter(|s| s.id != "mix_master")
            .map(|s| s.id.clone())
            .collect();
        if id != "mix_master" && !ids.iter().any(|s| s == id) {
            return;
        }
        if self.selected_scope != id {
            self.selected_scope = id.to_owned();
            self.workspace.chain.reset_owner();
            self.workspace.route_picker = None;
            self.workspace.inspector.set_offset(point(px(0.), px(0.)));
        }
        if id != "mix_master" {
            let index = ids.iter().position(|s| s == id).unwrap();
            let scroll = &self.workspace.mixer;
            let left = px(index as f32 * mixer_model::STRIP_WIDTH);
            let visible_left = -scroll.offset().x;
            let width = scroll.bounds().size.width;
            let offset = if left < visible_left {
                -left
            } else if left + px(mixer_model::STRIP_WIDTH) > visible_left + width {
                width - left - px(mixer_model::STRIP_WIDTH)
            } else {
                scroll.offset().x
            };
            scroll.set_offset(point(
                offset.clamp(-scroll.max_offset().x, px(0.)),
                scroll.offset().y,
            ));
        }
    }
}
