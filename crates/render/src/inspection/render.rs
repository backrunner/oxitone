use super::{
    capture::Capture,
    measure::{Level, Measurement},
    score::Score,
    timeline::Timeline,
};
use crate::RenderGraph;
use oxitone_core::{codes, OxitoneError};
use serde_json::{json, Value};

fn check_graph(graph: &RenderGraph) -> Result<(), OxitoneError> {
    if graph.faulted() {
        Err(OxitoneError::new(
            codes::REALTIME_FAULT,
            "non-finite master output during inspection",
        ))
    } else {
        Ok(())
    }
}

/// Every graph starts at frame zero and sees the full export's block boundaries.
/// A repeat of the unmodified graph measures the A/B noise floor in the same window.
pub(super) fn window(
    graph: &mut RenderGraph,
    mut paired: Option<(RenderGraph, RenderGraph)>,
    capture: &mut Capture,
    measurements: &mut [Measurement],
    score: &mut Score,
    t: &Timeline,
    render_end: u64,
) -> Result<Option<Value>, OxitoneError> {
    let block = graph.block_size;
    let [mut left, mut right, mut alt_l, mut alt_r, mut repeat_l, mut repeat_r] =
        std::array::from_fn(|_| vec![0.; block]);
    let mut residual = Level::default();
    let mut cursor = 0;
    while cursor < t.end {
        let n = (render_end - cursor).min(block as u64) as usize;
        capture.begin_block();
        graph.process_observed_block(&mut left[..n], &mut right[..n], capture)?;
        check_graph(graph)?;
        if let Some((variant, repeat)) = &mut paired {
            variant.process_offline_block(&mut alt_l[..n], &mut alt_r[..n])?;
            repeat.process_offline_block(&mut repeat_l[..n], &mut repeat_r[..n])?;
            check_graph(variant)?;
            check_graph(repeat)?;
        }
        score.block(&capture.notes, cursor + n as u64, t)?;
        let first = t.start.saturating_sub(cursor).min(n as u64) as usize;
        let last = (t.end - cursor).min(n as u64) as usize;
        if last > first {
            let frame = cursor + first as u64;
            for (signal, m) in capture.signals.iter().zip(measurements.iter_mut()) {
                m.write(
                    frame,
                    &signal.pcm[0][first..last],
                    &signal.pcm[1][first..last],
                    t,
                )?;
            }
            if paired.is_some() {
                let idx = capture.signals.len();
                measurements[idx].write(frame, &alt_l[first..last], &alt_r[first..last], t)?;
                for i in first..last {
                    residual.push(
                        f64::from(left[i]) - f64::from(repeat_l[i]),
                        f64::from(right[i]) - f64::from(repeat_r[i]),
                    );
                    left[i] -= alt_l[i];
                    right[i] -= alt_r[i];
                }
                measurements[idx + 1].write(frame, &left[first..last], &right[first..last], t)?;
            }
        }
        cursor += n as u64;
    }
    Ok(paired.map(|_| {
        json!({
            "identical":residual.peak_db().is_none(),
            "peakDifferenceDbfs":residual.peak_db(),
            "rmsDifferenceDbfs":residual.rms()
        })
    }))
}
