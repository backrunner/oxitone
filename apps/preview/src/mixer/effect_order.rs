use crate::{
    app::preview::Preview, document::wire::DocumentOperation,
    plugin::library::manager::CatalogEntry,
};
use gpui::{prelude::*, *};

impl Preview {
    /// Swap one insert with its neighbour; used by the Library detail and mixer menus.
    pub fn effect_order_operation(
        &self,
        owner: &str,
        instance: &str,
        direction: isize,
    ) -> Option<DocumentOperation> {
        let from = self
            .effect_chain(owner)?
            .iter()
            .position(|e| e.instance_id.as_deref() == Some(instance))?;
        self.effect_move_operation(owner, from, from.checked_add_signed(direction)?)
    }
    /// Move the insert at `from` to final index `to` as one builder-order permutation.
    pub fn effect_move_operation(
        &self,
        owner: &str,
        from: usize,
        to: usize,
    ) -> Option<DocumentOperation> {
        let builder_order = self.document.view.as_ref()?.arrangement_order.as_ref()?;
        let effects = self.effect_chain(owner)?;
        // Ordering is addressed by stable instances; legacy chains stay read-only.
        if from == to || to >= effects.len() || effects.iter().any(|e| e.instance_id.is_none()) {
            return None;
        }
        let channel = builder_order.channels.iter().position(|id| id == owner);
        let owner_index = channel.or_else(|| {
            builder_order
                .mixer_channels
                .iter()
                .position(|id| id == owner)
        })?;
        Some(DocumentOperation::Project {
            edit: crate::document::project_edit::ProjectEdit::EffectOrder {
                owner: if channel.is_some() { "channel" } else { "bus" }.into(),
                index: owner_index,
                order: moved(effects.len(), from, to),
            },
        })
    }
    fn effect_chain(&self, owner: &str) -> Option<&[oxitone_core::wire::EffectRef]> {
        let snapshot = &self.project.as_ref()?.snapshot;
        snapshot
            .channels
            .iter()
            .find(|channel| channel.id == owner)
            .map(|channel| channel.effect_chain.as_slice())
            .or_else(|| {
                snapshot
                    .mixer_channels
                    .iter()
                    .find(|bus| bus.id == owner)
                    .map(|bus| bus.inserts.as_slice())
            })
    }
    pub(crate) fn effect_order_controls(
        &self,
        entry: &CatalogEntry,
        cx: &mut Context<Self>,
    ) -> Div {
        let selected = self.document.configuration.selected.as_ref();
        let Some(usage) = entry
            .usages
            .iter()
            .find(|usage| usage.kind != "instrument" && selected == Some(&usage.handle()))
        else {
            return div();
        };
        let mut row = div().flex().gap_2();
        for (label, icon, direction) in [
            ("Move earlier in chain", crate::ui::icons::Icon::Left, -1),
            ("Move later in chain", crate::ui::icons::Icon::Right, 1),
        ] {
            if let Some(operation) =
                self.effect_order_operation(&usage.owner, &usage.handle(), direction)
            {
                row = row.child(
                    self.theme
                        .icon_button(format!("effect-order-{direction}"), icon, label)
                        .opacity(if self.document_ready() { 1. } else { 0.4 })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.document_request(operation.clone());
                            cx.notify();
                        })),
                );
            }
        }
        row
    }
}

/// Builder positions in their new order after moving `from` to final index `to`.
pub fn moved(len: usize, from: usize, to: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    let item = order.remove(from);
    order.insert(to, item);
    order
}

#[cfg(test)]
mod tests {
    use super::moved;

    #[test]
    fn moves_keep_every_builder_position_once() {
        assert_eq!(moved(4, 0, 2), [1, 2, 0, 3]);
        assert_eq!(moved(4, 3, 0), [3, 0, 1, 2]);
        assert_eq!(moved(3, 1, 2), [0, 2, 1]);
        assert_eq!(moved(2, 1, 0), [1, 0]);
    }
}
