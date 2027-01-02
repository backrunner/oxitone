//! Sample-accurate block splitting over the ABI's two sorted event lists.
//! Both lists are sorted by `frame_offset`; the walker yields contiguous
//! render segments between event offsets. At an offset carrying both kinds,
//! parameter events apply before note events (documented built-in ordering;
//! the ABI guarantees stability, not cross-list priority).

use oxitone_graph::{
    abi::{NoteEvent, ParameterEvent},
    TransportInfo,
};

/// One step of a block walk.
pub enum Walk<'a, 'e> {
    /// Parameter events at the current offset (applied first).
    Parameters(&'e [ParameterEvent<'a>]),
    /// Note events at the current offset (applied after parameters).
    Notes(&'e [NoteEvent]),
    /// Render `len` frames starting at `offset`.
    Render(usize, usize),
}

/// Walk one block in offset order, invoking `f` for each step. A single
/// callback keeps the borrow story simple for `&mut self` instances.
pub fn walk_block<'a>(
    frames: usize,
    note_events: &'a [NoteEvent],
    parameter_events: &[ParameterEvent<'a>],
    mut f: impl FnMut(Walk<'_, '_>),
) {
    let (mut ni, mut pi, mut pos) = (0usize, 0usize, 0usize);
    while pos < frames {
        let ps = pi;
        while pi < parameter_events.len() && parameter_events[pi].frame_offset as usize <= pos {
            pi += 1;
        }
        if pi > ps {
            f(Walk::Parameters(&parameter_events[ps..pi]));
        }
        let ns = ni;
        while ni < note_events.len() && note_events[ni].frame_offset as usize <= pos {
            ni += 1;
        }
        if ni > ns {
            f(Walk::Notes(&note_events[ns..ni]));
        }
        let next_p = parameter_events
            .get(pi)
            .map(|e| e.frame_offset as usize)
            .unwrap_or(frames);
        let next_n = note_events
            .get(ni)
            .map(|e| e.frame_offset as usize)
            .unwrap_or(frames);
        let end = next_p.min(next_n).min(frames);
        f(Walk::Render(pos, end - pos));
        pos = end;
    }
}

#[cfg(test)]
#[path = "../tests/unit/block.rs"]
mod tests;

/// Mean block tempo, or 120 BPM when the host supplies no usable transport.
pub(crate) fn mean_bpm(info: Option<TransportInfo>, frames: usize, sample_rate: f64) -> f64 {
    info.filter(|t| t.bpm.is_finite() && t.bpm > 0.)
        .map_or(120., |t| t.mean_bpm(frames, sample_rate))
}
