//! Paints one element subtree inside a GPUI layer, so its primitives share a single draw
//! order instead of each searching the scene's overlap tree. Inside a layer GPUI draws by
//! primitive kind (shadows, quads, paths, then text), and nested layers draw above; use it
//! only for subtrees whose own overlaps already follow that order, such as one Playlist clip.
use gpui::*;

pub struct PaintLayer {
    child: AnyElement,
    outset: Pixels,
}

/// `outset` widens the ordering bounds to cover shadows painted outside the element.
pub fn layer(child: impl IntoElement, outset: Pixels) -> PaintLayer {
    PaintLayer {
        child: child.into_any_element(),
        outset,
    }
}

impl IntoElement for PaintLayer {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for PaintLayer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    // The child's own layout node is reused, so position, size and hit testing are unchanged.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        window.paint_layer(bounds.dilate(self.outset), |window| child.paint(window, cx));
    }
}
