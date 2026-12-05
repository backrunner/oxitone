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
            gap: None,
            moved: false,
        });
    }
    pub fn move_insert_drag(&mut self, position: Point<Pixels>) {
        let slots = self.insert_drag_slots();
        let Some(drag) = &mut self.document.mixer.insert.drag else {
            return;
        };
        drag.moved |= (position - drag.anchor).magnitude() > f64::from(THRESHOLD);
        // Only an editable, instance-addressed chain previews a drop position.
        drag.gap = (drag.moved && !slots.is_empty()).then(|| gap(&slots, position.y));
    }
    /// Bounds for the dragged chain on its surface, or empty when it cannot be reordered.
    fn insert_drag_slots(&self) -> Vec<Bounds<Pixels>> {
        let Some(drag) = &self.document.mixer.insert.drag else {
            return Vec::new();
        };
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let Some(strip) = crate::mixer::model::strips(project)
            .iter()
            .find(|s| s.id == drag.owner)
        else {
            return Vec::new();
        };
        let len = strip.effects.len();
        if !self.document_ready() || len < 2 || strip.effects.iter().any(|e| e.instance.is_none()) {
            return Vec::new();
        }
        let bounds = self.document.mixer.insert.bounds.borrow();
        (0..len)
            .map(|i| {
                bounds
                    .get(&(drag.surface, drag.owner.clone(), Zone::Insert(i)))
                    .copied()
            })
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default()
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
            gap if gap == len && index + 1 == len => Some(false),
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
mod tests {
    use super::{destination, gap};
    use gpui::{point, px, size, Bounds};

    fn rows(count: usize) -> Vec<Bounds<gpui::Pixels>> {
        (0..count)
            .map(|i| Bounds::new(point(px(0.), px(i as f32 * 20.)), size(px(80.), px(18.))))
            .collect()
    }

    #[test]
    fn gap_counts_slot_centres_above_the_pointer() {
        let slots = rows(3);
        assert_eq!(gap(&slots, px(-5.)), 0);
        assert_eq!(gap(&slots, px(8.)), 0);
        assert_eq!(gap(&slots, px(10.)), 1);
        assert_eq!(gap(&slots, px(31.)), 2);
        assert_eq!(gap(&slots, px(200.)), 3);
    }

    #[test]
    fn gaps_beside_the_source_keep_the_order() {
        assert_eq!(destination(1, 1), None);
        assert_eq!(destination(1, 2), None);
        assert_eq!(destination(1, 0), Some(0));
        assert_eq!(destination(1, 3), Some(2));
        assert_eq!(destination(0, 3), Some(2));
        assert_eq!(destination(2, 0), Some(0));
    }
}
