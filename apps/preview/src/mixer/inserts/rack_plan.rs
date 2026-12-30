//! Pure height planning for the strip rack's three areas: source or input route, the FX well
//! and sends. Inserts take priority; when they overflow, the well ends with "+N more".

/// Single-line insert, add, overflow and send row.
pub const ROW: f32 = 20.;
/// Insert or source whose name wraps onto a second line.
pub const TALL: f32 = 28.;
/// Source tile height for a single-line instrument name.
pub const SOURCE: f32 = 22.;
/// Section label above the sends. The FX count lives in the strip header.
pub const LABEL: f32 = 15.;
/// Space separating the source, FX and sends areas.
pub const AREA_GAP: f32 = 4.;
/// Top inset so the first drop line is not clipped.
pub const INSET: f32 = 3.;
/// Divider between well rows.
pub const LINE: f32 = 1.;
/// Gap between send rows.
pub const SEND_GAP: f32 = 3.;
const WELL_BORDER: f32 = 2.;
pub const FIRST_WELL_ROW: f32 = AREA_GAP + WELL_BORDER + ROW;

/// Budget two lines per effect without a second text measurement pass. The strip
/// planner still uses measured rows, so each visible slot can be a single line.
pub fn height_bound(source: f32, inserts: usize, editable: bool, sends: usize) -> f32 {
    let mut height = INSET + source;
    if inserts > 0 || editable {
        height += AREA_GAP + WELL_BORDER + inserts as f32 * (TALL + LINE) - LINE;
        if editable {
            height += ROW + LINE;
        }
    }
    if sends > 0 {
        height += AREA_GAP + LABEL + sends as f32 * (ROW + SEND_GAP) - SEND_GAP;
    }
    height
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Insert(usize),
    Add,
    More,
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    /// Rows of the FX well; empty hides the FX area.
    pub well: Vec<Entry>,
    pub sends: usize,
}

/// Even at minimum row height this prefix proves overflow. The rest of a
/// long chain never needs text measurement to render its strip.
pub fn measurement_limit(height: f32) -> usize {
    (height / ROW).floor() as usize + 1
}

/// Fit the areas into `height`. `source` is the bank-wide source or routing row height and
/// `inserts` the measured prefix of insert rows.
pub fn plan(source: f32, inserts: &[f32], editable: bool, sends: usize, height: f32) -> Plan {
    let mut left = height - INSET - source;
    let mut gap = AREA_GAP;
    let mut well = Vec::new();
    if (!inserts.is_empty() || editable) && left >= gap + WELL_BORDER + ROW {
        left -= gap + WELL_BORDER;
        gap = AREA_GAP;
        let add = if editable { ROW + LINE } else { 0. };
        let total = inserts.iter().map(|h| h + LINE).sum::<f32>() + add - LINE;
        if total <= left {
            well.extend((0..inserts.len()).map(Entry::Insert));
            if editable {
                well.push(Entry::Add);
            }
            left -= total;
        } else {
            let (mut used, mut shown) = (0., 0);
            while shown < inserts.len() && used + inserts[shown] + LINE + ROW <= left {
                used += inserts[shown] + LINE;
                shown += 1;
            }
            well.extend((0..shown).map(Entry::Insert));
            well.push(Entry::More);
            left -= used + ROW;
        }
    }
    let room = ((left - gap - LABEL + SEND_GAP) / (ROW + SEND_GAP)).floor();
    Plan {
        well,
        sends: if room >= 1. {
            sends.min(room as usize)
        } else {
            0
        },
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/inserts/rack_plan.rs"]
mod tests;
