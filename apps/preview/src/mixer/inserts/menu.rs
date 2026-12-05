//! Slot context menu shared by the strip rack and Chain panel, so every slot command is
//! discoverable in one place instead of hidden behind single-purpose right clicks.
use crate::{app::preview::Preview, ui::icons::Icon};
use gpui::*;

pub struct InsertMenu {
    pub owner: String,
    /// `None` addresses the channel instrument (the chain source).
    pub index: Option<usize>,
    pub at: Point<Pixels>,
    /// Opened from an insert's wet/dry knob rather than the slot itself.
    pub mix: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    Replace,
    Bypass,
    Earlier,
    Later,
    Remove,
    ResetMix,
    Automate,
    EditAutomation,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open editor",
            Self::Replace => "Replace…",
            Self::Bypass => "Bypass",
            Self::Earlier => "Move up",
            Self::Later => "Move down",
            Self::Remove => "Remove",
            Self::ResetMix => "Reset to 100%",
            Self::Automate => "Create automation clip",
            Self::EditAutomation => "Edit automation",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Self::Open => Icon::Effect,
            Self::Replace => Icon::Loop,
            Self::Bypass => Icon::Minus,
            Self::Earlier => Icon::ChevronUp,
            Self::Later => Icon::ChevronDown,
            Self::Remove => Icon::Close,
            Self::ResetMix => Icon::Undo,
            Self::Automate => Icon::Curve,
            Self::EditAutomation => Icon::Draw,
        }
    }
    /// Groups are separated by a rule above these commands.
    pub fn separated(self) -> bool {
        matches!(self, Self::Bypass | Self::Remove | Self::Automate)
    }
}

/// Commands for a slot or its mix knob; an instrument source can only be opened or replaced.
pub fn actions(index: Option<usize>, mix: bool) -> &'static [Action] {
    if mix {
        &[Action::ResetMix, Action::Automate, Action::EditAutomation]
    } else if index.is_some() {
        &[
            Action::Open,
            Action::Replace,
            Action::Bypass,
            Action::Earlier,
            Action::Later,
            Action::Remove,
        ]
    } else {
        &[Action::Open, Action::Replace]
    }
}

impl Preview {
    pub fn open_insert_menu(&mut self, owner: &str, index: Option<usize>, at: Point<Pixels>) {
        self.open_menu(owner, index, at, false);
    }
    pub fn open_mix_menu(&mut self, owner: &str, index: usize, at: Point<Pixels>) {
        self.open_menu(owner, Some(index), at, true);
    }
    fn open_menu(&mut self, owner: &str, index: Option<usize>, at: Point<Pixels>, mix: bool) {
        self.select_mixer(owner);
        self.document.mixer.insert.drag = None;
        self.document.mixer.insert.menu = Some(InsertMenu {
            owner: owner.to_owned(),
            index,
            at,
            mix,
        });
    }
    /// Whether `action` can run now; Open stays available in read-only previews.
    pub fn insert_action_enabled(&self, menu: &InsertMenu, action: Action) -> bool {
        let ready = self.document_ready();
        let Some(strip) = self.project.as_ref().and_then(|p| {
            crate::mixer::model::strips(p)
                .iter()
                .find(|s| s.id == menu.owner)
        }) else {
            return false;
        };
        let slot = menu.index.filter(|i| *i < strip.effects.len());
        match (action, slot) {
            (Action::Open, _) => true,
            (Action::Replace, _) => ready,
            (Action::Bypass | Action::Remove, Some(i)) => {
                ready && strip.effects[i].instance.is_some()
            }
            (Action::Earlier | Action::Later, Some(i)) => {
                let to = if action == Action::Earlier {
                    i.checked_sub(1)
                } else {
                    Some(i + 1)
                };
                ready
                    && to
                        .and_then(|to| self.effect_move_operation(&menu.owner, i, to))
                        .is_some()
            }
            (Action::ResetMix | Action::Automate | Action::EditAutomation, Some(i)) => {
                self.mix_action_enabled(strip, i, action)
            }
            _ => false,
        }
    }
    pub fn insert_menu_action(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.document.mixer.insert.menu.take() else {
            return;
        };
        if !self.insert_action_enabled(&menu, action) {
            return;
        }
        let Some(strip) = self.project.as_ref().and_then(|p| {
            crate::mixer::model::strips(p)
                .iter()
                .find(|s| s.id == menu.owner)
        }) else {
            return;
        };
        let Some(index) = menu.index else {
            let (target, slot) = (
                crate::plugin::details::DetailTarget::Instrument(strip.id.clone()),
                strip.instrument_slot(),
            );
            match action {
                Action::Open => {
                    self.open_plugin(target, cx);
                }
                _ => self.choose_plugin(slot, window),
            }
            return;
        };
        let (target, slot, bypass) = (
            strip.insert_target(index),
            strip.insert_slot(index),
            strip.effects[index].bypass,
        );
        if menu.mix {
            self.mix_action(&menu.owner, index, action, window);
            return;
        }
        match action {
            Action::Open => {
                self.open_plugin(target, cx);
            }
            Action::Replace => self.choose_plugin(slot, window),
            Action::Bypass => self.set_insert_bypass(&target, !bypass),
            Action::Remove => self.remove_plugin_slot(&slot),
            Action::Earlier | Action::Later => {
                let to = if action == Action::Earlier {
                    index - 1
                } else {
                    index + 1
                };
                if let Some(operation) = self.effect_move_operation(&menu.owner, index, to) {
                    self.document_request(operation);
                }
            }
            Action::ResetMix | Action::Automate | Action::EditAutomation => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{actions, Action};

    #[test]
    fn instrument_source_only_opens_or_replaces() {
        assert_eq!(actions(None, false), [Action::Open, Action::Replace]);
        assert!(actions(Some(0), false).contains(&Action::Remove));
        assert!(actions(Some(0), false).contains(&Action::Bypass));
    }

    #[test]
    fn mix_knob_menu_offers_reset_and_automation() {
        let mix = actions(Some(0), true);
        assert_eq!(mix[0], Action::ResetMix);
        assert!(mix.contains(&Action::Automate) && !mix.contains(&Action::Remove));
    }
}
