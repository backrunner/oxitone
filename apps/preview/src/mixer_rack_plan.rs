//! Pure height planning for the strip rack's three areas: instrument source, the FX well
//! and sends. Inserts take priority; when they overflow, the well ends with "+N more".

/// Single-line insert, add, overflow and send row.
pub const ROW: f32 = 20.;
/// Insert or source whose name wraps onto a second line.
pub const TALL: f32 = 31.;
/// Source tile height for a single-line instrument name.
pub const SOURCE: f32 = 22.;
/// Section label above the FX well and the sends.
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
    More(usize),
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    /// Rows of the FX well; empty hides the FX area.
    pub well: Vec<Entry>,
    pub sends: usize,
}

/// Fit the areas into `height`. `source` is the source tile height (channels only) and
/// `inserts` the measured height of each insert row.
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
    if (!inserts.is_empty() || editable) && left >= gap + LABEL + WELL_BORDER + ROW {
        left -= gap + LABEL + WELL_BORDER;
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
            well.push(Entry::More(inserts.len() - shown));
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
mod tests {
    use super::{plan, Entry, ROW, SOURCE, TALL};

    #[test]
    fn everything_fits_in_a_tall_strip() {
        let p = plan(Some(SOURCE), &[ROW, TALL], true, 2, 400.);
        assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::Add]);
        assert_eq!(p.sends, 2);
    }

    #[test]
    fn overflowing_inserts_collapse_and_hide_add() {
        // 4 inset + 22 source + 7 gap + 15 label + 2 border leave 62 px: two rows and "+N".
        let p = plan(Some(SOURCE), &[ROW, ROW, ROW], true, 2, 112.);
        assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::More(1)]);
        assert_eq!(p.sends, 0);
        let p = plan(Some(SOURCE), &[TALL, ROW], true, 0, 92.);
        assert_eq!(p.well, [Entry::More(2)]);
    }

    #[test]
    fn empty_read_only_buses_have_no_fx_area() {
        let p = plan(None, &[], false, 1, 60.);
        assert!(p.well.is_empty());
        assert_eq!(p.sends, 1);
    }

    #[test]
    fn sends_need_their_label_and_a_full_row() {
        assert_eq!(plan(None, &[], false, 3, 4. + 15. + 19.).sends, 0);
        assert_eq!(plan(None, &[], false, 3, 4. + 15. + 20.).sends, 1);
        assert_eq!(plan(None, &[], false, 3, 4. + 15. + 43.).sends, 2);
    }
}
