//! Drag a Library plugin onto the mixer. An effect appends to the strip or Chain under the
//! pointer, or replaces the insert it is dropped on; an instrument replaces a channel source.
//! One release is one `assignPlugin` transaction, exactly like the picker.
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    mixer::inserts::insert::{Surface, Zone},
    mixer::model::{strips, Strip},
    plugin::library::manager::LibrarySection,
    workspace::windows::manager::WindowId,
};
use gpui::*;

const THRESHOLD: f32 = 4.;

pub struct PluginDrag {
    pub handle: String,
    pub name: String,
    pub instrument: bool,
    anchor: Point<Pixels>,
    pub position: Point<Pixels>,
    pub moved: bool,
    pub drop: Option<PluginDrop>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDrop {
    pub surface: Surface,
    pub owner: String,
    /// Insert an effect replaces; `None` appends an effect or replaces the instrument.
    pub slot: Option<usize>,
}

/// Drop meaning for a plugin kind over a zone of `strip`; `None` rejects the drop.
pub fn resolve(strip: &Strip, zone: Zone, instrument: bool) -> Option<Option<usize>> {
    if instrument {
        return strip.instrument.then_some(None);
    }
    Some(match zone {
        Zone::Insert(i) if strip.effects.get(i).is_some_and(|e| e.instance.is_some()) => Some(i),
        _ => None,
    })
}

impl Preview {
    /// Library row press: selects like a click (a double press toggles usages) and arms a drag.
    pub fn press_library_row(
        &mut self,
        handle: String,
        event: &MouseDownEvent,
        window: &mut Window,
    ) {
        self.select_library_plugin(handle.clone());
        if event.click_count == 2 {
            self.toggle_library_section(LibrarySection::Uses);
        }
        self.workspace_focus.focus(window);
        let Some(entry) = self
            .library_entries()
            .into_iter()
            .find(|e| e.handle == handle)
        else {
            return;
        };
        if event.click_count != 1 || entry.availability != "available" || !self.document_ready() {
            return;
        }
        let (name, instrument) = (entry.display_name.clone(), entry.kind == "instrument");
        // Only zones painted after the press may receive the drop.
        self.document.mixer.insert.bounds.borrow_mut().clear();
        self.document.mixer.insert.library = Some(PluginDrag {
            handle,
            name,
            instrument,
            anchor: event.position,
            position: event.position,
            moved: false,
            drop: None,
        });
    }
    pub fn move_plugin_drop(&mut self, position: Point<Pixels>) {
        let drop = self.plugin_drop_at(position);
        let Some(drag) = &mut self.document.mixer.insert.library else {
            return;
        };
        drag.moved |= (position - drag.anchor).magnitude() > f64::from(THRESHOLD);
        drag.position = position;
        drag.drop = drop.filter(|_| drag.moved);
    }
    fn plugin_drop_at(&self, position: Point<Pixels>) -> Option<PluginDrop> {
        let drag = self.document.mixer.insert.library.as_ref()?;
        // Floating windows above the mixer (the Library itself included) shield it.
        if self
            .document
            .windows
            .hit(position)
            .is_some_and(|id| id != WindowId::Mixer)
        {
            return None;
        }
        let (surface, owner, zone) = {
            let bounds = self.document.mixer.insert.bounds.borrow();
            // Slots sit inside their strip zone, so an insert under the pointer wins.
            let key = bounds
                .iter()
                .filter(|(_, b)| b.contains(&position))
                .map(|(key, _)| key)
                .min_by_key(|(_, _, zone)| *zone == Zone::Strip)?;
            key.clone()
        };
        let strip = strips(self.project.as_ref()?)
            .iter()
            .find(|s| s.id == owner)?;
        let slot = resolve(strip, zone, drag.instrument)?;
        Some(PluginDrop {
            surface,
            owner,
            slot,
        })
    }
    pub fn finish_plugin_drop(&mut self) {
        let Some(drag) = self.document.mixer.insert.library.take() else {
            return;
        };
        let Some(drop) = drag.drop.filter(|_| drag.moved) else {
            if drag.moved {
                self.status = "Drop a plugin on a mixer strip or insert".into();
            }
            return;
        };
        let Some(strip) = self
            .project
            .as_ref()
            .and_then(|p| strips(p).iter().find(|s| s.id == drop.owner))
        else {
            return;
        };
        let slot = match (drag.instrument, drop.slot) {
            (true, _) => strip.instrument_slot(),
            (false, Some(index)) => strip.insert_slot(index),
            (false, None) => strip.add_slot(),
        };
        self.document_request(DocumentOperation::AssignPlugin {
            plugin: drag.handle,
            owner: slot.owner,
            target: slot.target,
            instance: slot.instance,
        });
    }
    /// Whether the current Library drag would land on this zone (`slot` = replaced insert).
    pub fn plugin_drop_target(&self, surface: Surface, owner: &str, slot: Option<usize>) -> bool {
        self.document
            .mixer
            .insert
            .library
            .as_ref()
            .and_then(|d| d.drop.as_ref())
            .is_some_and(|d| d.surface == surface && d.owner == owner && d.slot == slot)
    }
}

/// Accent frame laid over a strip or Chain panel that will receive the drop.
pub fn highlight(t: crate::ui::theme::Theme) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(4.))
        .border_2()
        .border_color(rgb(t.accent))
        .bg(crate::app::preview::alpha(t.accent, 0.06))
}

/// Pointer label naming the drop result; snapped inside the window near its edges.
pub fn ghost(this: &Preview) -> AnyElement {
    let t = this.theme;
    let Some(drag) = this
        .document
        .mixer
        .insert
        .library
        .as_ref()
        .filter(|d| d.moved)
    else {
        return div().into_any_element();
    };
    let target = drag.drop.as_ref().and_then(|drop| {
        let strip = strips(this.project.as_ref()?)
            .iter()
            .find(|s| s.id == drop.owner)?;
        Some(match (drag.instrument, drop.slot) {
            (true, _) => format!("{} · Replace instrument", strip.name),
            (false, Some(i)) => format!("{} · Replace {}", strip.name, strip.effects[i].name),
            (false, None) => format!("{} · Add effect", strip.name),
        })
    });
    let label = div()
        .whitespace_nowrap()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(t.panel))
        .border_1()
        .border_color(rgb(if target.is_some() { t.accent } else { t.muted }))
        .text_size(px(11.))
        .child(format!(
            "{} → {}",
            drag.name,
            target.unwrap_or_else(|| if drag.instrument {
                "Drop on a channel strip".into()
            } else {
                "Drop on a mixer strip or insert".into()
            })
        ));
    deferred(
        anchored()
            .anchor(Corner::TopLeft)
            .position(drag.position + point(px(14.), px(16.)))
            .snap_to_window_with_margin(px(8.))
            .child(label),
    )
    .with_priority(2)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::resolve;
    use crate::{
        mixer::inserts::insert::Zone,
        mixer::model::{EffectSlot, Strip},
    };

    fn strip(instrument: bool) -> Strip {
        let effect = |instance: Option<&str>| EffectSlot {
            instance: instance.map(str::to_owned),
            name: "Delay".into(),
            visualizer: false,
            bypass: false,
            mix: 1.,
            mix_lanes: Vec::new(),
        };
        Strip {
            id: "c".into(),
            name: "Keys".into(),
            kind: "Wavetable".into(),
            instrument,
            index: 1,
            color_index: 0,
            level: 1.,
            pan: 0.,
            mute: false,
            solo: false,
            effects: vec![effect(Some("fx")), effect(None)],
            outputs: vec![],
            inputs: vec![],
        }
    }

    #[test]
    fn effects_replace_addressed_inserts_and_otherwise_append() {
        assert_eq!(resolve(&strip(true), Zone::Insert(0), false), Some(Some(0)));
        assert_eq!(resolve(&strip(true), Zone::Strip, false), Some(None));
        // Legacy inserts without an instance cannot be replaced by identity.
        assert_eq!(resolve(&strip(false), Zone::Insert(1), false), Some(None));
    }

    #[test]
    fn instruments_only_land_on_channels() {
        assert_eq!(resolve(&strip(true), Zone::Insert(0), true), Some(None));
        assert_eq!(resolve(&strip(false), Zone::Strip, true), None);
    }
}
