//! Drag an insert within its chain. Release without movement opens the instance; a move
//! commits one effect-order transaction. Inserts never change owner, keeping identities.
use crate::{
    app::preview::Preview,
    mixer::inserts::insert::{Surface, Zone},
};
use gpui::*;

const THRESHOLD: f32 = 4.;

pub struct InsertDrag {
    pub surface: Surface,
    pub owner: String,
    pub from: usize,
    pub anchor: Point<Pixels>,
    position: Point<Pixels>,
    /// Insertion gap (0..=len) under the pointer once the drag has moved.
    pub gap: Option<usize>,
    pub moved: bool,
}
impl InsertDrag {
    /// Final index for the current gap; `None` when releasing here keeps the order.
    pub fn destination(&self) -> Option<usize> {
        destination(self.from, self.gap?)
    }
}

/// Gap under `y` among slot rectangles sorted by index: slots whose centre is above it.
pub fn gap(slots: &[Bounds<Pixels>], y: Pixels) -> usize {
    slots.iter().filter(|b| b.center().y < y).count()
}

pub fn destination(from: usize, gap: usize) -> Option<usize> {
    let to = if gap > from { gap - 1 } else { gap };
    (to != from).then_some(to)
}

impl Preview {
    pub fn begin_insert_drag(
        &mut self,
        surface: Surface,
        owner: &str,
        from: usize,
        event: &MouseDownEvent,
    ) {
        self.document.mixer.insert.menu = None;
        self.document.mixer.insert.drag = Some(InsertDrag {
            surface,
            owner: owner.to_owned(),
            from,
            anchor: event.position,
            position: event.position,
            gap: None,
            moved: false,
        });
    }
    pub fn move_insert_drag(&mut self, position: Point<Pixels>) {
        let gap = self.insert_gap(position);
        let Some(drag) = &mut self.document.mixer.insert.drag else {
            return;
        };
        drag.moved |= (position - drag.anchor).magnitude() > f64::from(THRESHOLD);
        drag.position = position;
        // Only an editable, instance-addressed chain previews a drop position.
        drag.gap = gap.filter(|_| drag.moved);
    }
    /// The horizontal lane is virtualized. Never infer its indices by counting the
    /// visible (possibly clipped) hit rectangles.
    fn insert_gap(&self, position: Point<Pixels>) -> Option<usize> {
        let drag = self.document.mixer.insert.drag.as_ref()?;
        let strip = crate::mixer::model::strips(self.project.as_ref()?)
            .iter()
            .find(|s| s.id == drag.owner)?;
        let len = strip.effects.len();
        if !self.document_ready() || len < 2 || strip.effects.iter().any(|e| e.instance.is_none()) {
            return None;
        }
        let bounds = self.document.mixer.insert.bounds.borrow();
        let area = bounds.get(&(drag.surface, drag.owner.clone(), Zone::Strip))?;
        if !area.contains(&position)
            || self
                .document
                .windows
                .hit(position)
                .is_some_and(|id| id != crate::workspace::windows::manager::WindowId::Mixer)
        {
            return None;
        }
        if drag.surface == Surface::Chain {
            let chain = &self.workspace.chain;
            let x = position.x - area.left() - chain.scroll.offset().x;
            return Some(chain.layout.get().gap(f32::from(x), strip.instrument, len));
        }
        let slots: Vec<_> = (0..len)
            .map_while(|i| {
                bounds
                    .get(&(Surface::Rack, drag.owner.clone(), Zone::Insert(i)))
                    .copied()
            })
            .collect();
        if slots.is_empty()
            || position.y < slots.first()?.top()
            || position.y > slots.last()?.bottom()
        {
            return None;
        }
        Some(gap(&slots, position.y))
    }

    pub fn scroll_chain_drag(&mut self) {
        let Some(drag) = self
            .document
            .mixer
            .insert
            .drag
            .as_ref()
            .filter(|d| d.surface == Surface::Chain && d.gap.is_some())
        else {
            return;
        };
        let position = drag.position;
        let handle = &self.workspace.chain.scroll;
        let area = handle.bounds();
        let amount = crate::mixer::chain::layout::edge_scroll(
            f32::from(position.x - area.left()),
            f32::from(area.size.width),
        );
        if amount != 0. {
            crate::mixer::chain::state::scroll(handle, amount);
            self.move_insert_drag(position);
        }
    }
    pub fn finish_insert_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.document.mixer.insert.drag.take() else {
            return;
        };
        if !drag.moved {
            let Some(project) = &self.project else {
                return;
            };
            let target = crate::mixer::model::strips(project)
                .iter()
                .find(|s| s.id == drag.owner)
                .filter(|s| drag.from < s.effects.len())
                .map(|s| s.insert_target(drag.from));
            if let Some(target) = target {
                self.select_mixer(&drag.owner);
                self.open_plugin(target, cx);
            }
            return;
        }
        if let Some(operation) = drag
            .destination()
            .and_then(|to| self.effect_move_operation(&drag.owner, drag.from, to))
        {
            self.document_request(operation);
        }
    }
    /// Drop marker for slot `index`: `Some(true)` above it, `Some(false)` below the last slot.
    pub fn insert_drop_marker(
        &self,
        surface: Surface,
        owner: &str,
        index: usize,
        len: usize,
    ) -> Option<bool> {
        let drag = self.document.mixer.insert.drag.as_ref()?;
        if drag.surface != surface || drag.owner != owner {
            return None;
        }
        drag.destination()?;
        match drag.gap? {
            gap if gap == index => Some(true),
            gap if gap == index + 1
                && (gap == len
                    || !self.document.mixer.insert.bounds.borrow().contains_key(&(
                        surface,
                        owner.to_owned(),
                        Zone::Insert(gap),
                    ))) =>
            {
                Some(false)
            }
            _ => None,
        }
    }
    pub fn insert_dragging(&self, surface: Surface, owner: &str, index: usize) -> bool {
        self.document
            .mixer
            .insert
            .drag
            .as_ref()
            .is_some_and(|d| d.moved && d.surface == surface && d.owner == owner && d.from == index)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/inserts/drag.rs"]
mod tests;
