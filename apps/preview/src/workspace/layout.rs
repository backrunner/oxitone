//! Panel sizing uses the measured workspace, never fixed title/status deductions.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum EditorMode {
    #[default]
    Split,
    Piano,
    Mixer,
}
pub const DIVIDER: f32 = 8.;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum DockMode {
    #[default]
    Piano,
    Mixer,
    Split,
}
pub const ANALYSIS_BAR: f32 = 24.;
pub const MIN_BROWSER: f32 = 190.;
pub const MIN_CODE: f32 = 320.;
// Keep the same usable split as the default 1060 px window with Code open.
pub const MIN_DESKTOP: f32 = 516.;

/// A single measurement for the rendered sidebars, their divider origins and DAW hit tests.
/// Shrinking the window doesn't overwrite the user's preferred sizes.
pub struct WorkspaceWidths {
    pub browser: Option<f32>,
    pub desktop: f32,
    pub code: Option<f32>,
}

impl WorkspaceWidths {
    pub fn new(viewport: f32, browser: Option<f32>, code: Option<f32>) -> Self {
        let dividers = u8::from(browser.is_some()) + u8::from(code.is_some());
        let content = viewport - 2. * crate::ui::island::GUTTER - f32::from(dividers) * DIVIDER;
        let sides = content - MIN_DESKTOP;
        let for_browser = sides - if code.is_some() { MIN_CODE } else { 0. };
        let browser = browser.map(|width| width.clamp(MIN_BROWSER, for_browser.max(MIN_BROWSER)));
        let remaining = sides - browser.unwrap_or_default();
        let code = code.map(|width| width.clamp(MIN_CODE, remaining.max(MIN_CODE)));
        let desktop = content - browser.unwrap_or_default() - code.unwrap_or_default();
        Self {
            browser,
            desktop,
            code,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PanelLayout {
    pub height: f32,
    pub editor: f32,
    pub piano: f32,
    pub mixer: f32,
    pub scopes: f32,
    pub max_editor: f32,
}
/// Default split lands on a complete mixer strip. Manual divider drags stay continuous.
pub fn initial_split(width: f32) -> f32 {
    let available = (width - DIVIDER).max(1.);
    let strip = crate::mixer::model::STRIP_WIDTH;
    // One pinned Master divider and a vertical scroll lane.
    let strips = ((available * 0.46 - 11.) / strip).round().max(1.);
    (1. - (strips * strip + 11.) / available).clamp(0.4, 0.62)
}

impl PanelLayout {
    /// The last workspace measurement can lag a resize. Bound this frame by the
    /// window and only deduct siblings whose layout cannot shrink.
    pub fn arrangement_limit(&self, window_height: f32, docked: bool) -> f32 {
        let dock = if docked { self.editor + DIVIDER } else { 0. };
        let scopes = if self.scopes > 0. {
            self.scopes + DIVIDER + ANALYSIS_BAR
        } else {
            0.
        };
        (window_height - dock - scopes).max(120.)
    }

    pub fn new(width: f32, height: f32, editor: f32, fraction: f32, scopes: Option<f32>) -> Self {
        let width = width.max(1.);
        let analysis_bar = if scopes.is_some() { ANALYSIS_BAR } else { 0. };
        let scopes = scopes.map_or(0., |s| s.clamp(60., (height * 0.35).max(60.)) + DIVIDER);
        let height = (height - analysis_bar - scopes).max(1.);
        let max_editor = (height - 120. - DIVIDER).max(120.);
        let editor = editor.clamp(220_f32.min(max_editor), max_editor);
        let available = (width - DIVIDER).max(1.);
        let piano = (available * fraction).clamp(
            360_f32.min(available * 0.5),
            (available - 340.).max(available * 0.5),
        );
        Self {
            height,
            editor,
            piano,
            mixer: available - piano,
            scopes: (scopes - DIVIDER).max(0.),
            max_editor,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workspace/layout.rs"]
mod tests;
