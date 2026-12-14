//! Pure height planning for the strip rack's three areas: instrument source, the FX well
//! and sends. Inserts take priority; when they overflow, the well ends with "+N more".

/// Single-line insert, add, overflow and send row.
pub const ROW: f32 = 20.;
/// Insert or source whose name wraps onto a second line.
pub const TALL: f32 = 31.;
/// Source tile height for a single-line instrument name.
pub const SOURCE: f32 = 22.;
/// Section label above the sends. The FX count lives in the strip header.
pub const LABEL: f32 = 15.;
/// Space separating the source, FX and sends areas.
pub const AREA_GAP: f32 = 7.;
/// Top inset so the first drop line is not clipped.
pub const INSET: f32 = 4.;
/// Divider between well rows.
pub const LINE: f32 = 1.;
/// Gap between send rows.
pub const SEND_GAP: f32 = 3.;
const WELL_BORDER: f32 = 2.;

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

/// Fit the areas into `height`. `source` is the source tile height (channels only) and
/// `inserts` the measured prefix of insert rows.
pub fn plan(
    source: Option<f32>,
    inserts: &[f32],
    editable: bool,
    sends: usize,
    height: f32,
) -> Plan {
    let mut left = height - INSET - source.unwrap_or(0.);
    let mut gap = if source.is_some() { AREA_GAP } else { 0. };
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
