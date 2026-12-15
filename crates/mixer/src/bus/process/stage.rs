//! Bus-local DSP stage (inserts, fader/balance, metering) and deterministic
//! send, auxiliary route, and Master delivery. RT-safe.

use oxitone_core::OxitoneError;
use oxitone_dsp::gain_pan::stereo_balance_gains;
use oxitone_graph::execution::{Execution, ProcessPosition};

use super::super::{insert, route, Bus};

/// Bus-local DSP stage (inserts, fader/balance, and meter). Independent across
/// all buses in the same DAG level; preserves `sum_l`/`sum_r` for pre-fader
/// sends delivered in [`deliver_bus_outputs`]. RT-safe.
pub(super) fn process_bus_local<E: Execution>(
    bus: &mut Bus,
    frames: usize,
    any_solo: bool,
    sample_rate: f64,
    position: &ProcessPosition,
) -> Result<(), OxitoneError> {
    insert::process::process::<E>(bus, frames, sample_rate, position)?;

    // Fader: smoothed level, smoothed unity-center stereo balance, click-free mute/solo gate.
    let target_audible = if !(bus.mute || (any_solo && !bus.solo && !bus.is_master)) {
        1.0
    } else {
        0.0
    };
    if bus.first_audio {
        bus.audible_gain.set_target(target_audible, 0);
        bus.audible_target = target_audible;
        if frames > 0 {
            bus.first_audio = false;
        }
    } else if (target_audible - bus.audible_target).abs() > 0.5 {
        bus.audible_gain
            .set_target(target_audible, bus.mute_ramp_samples);
        bus.audible_target = target_audible;
    }
    let has_auxiliary = bus.inserts.iter().any(|slot| !slot.outputs.is_empty());
    if bus.level.is_settled()
        && bus.balance.is_settled()
        && bus.audible_gain.is_settled()
        && !has_auxiliary
    {
        let (gain_l, gain_r) = stereo_balance_gains(bus.balance.value());
        let gain = bus.level.value() * bus.audible_gain.value();
        let gl = gain * gain_l;
        let gr = gain * gain_r;
        if gl == 0.0 && gr == 0.0 {
            bus.out_l[..frames].fill(0.0);
            bus.out_r[..frames].fill(0.0);
        } else {
            for n in 0..frames {
                bus.out_l[n] = bus.sum_l[n] * gl;
                bus.out_r[n] = bus.sum_r[n] * gr;
            }
        }
    } else {
        for n in 0..frames {
            let gain = bus.level.next_sample() * bus.audible_gain.next_sample();
            let (gain_l, gain_r) = stereo_balance_gains(bus.balance.next_sample());
            let gl = gain * gain_l;
            let gr = gain * gain_r;
            bus.out_l[n] = bus.sum_l[n] * gl;
            bus.out_r[n] = bus.sum_r[n] * gr;
            if has_auxiliary {
                for slot in &mut bus.inserts {
                    for out in &mut slot.outputs {
                        out.aligned[0][n] *= gl;
                        out.aligned[1][n] *= gr;
                    }
                }
            }
        }
    }

    bus.meter
        .add_block(&bus.out_l[..frames], &bus.out_r[..frames]);
    Ok(())
}

/// Deterministic sequential send/route/Master summation for `buses[i]`.
/// `buses[i]`'s destinations all come after `i` (topological order), so
/// `split_at_mut` hands both over safely. RT-safe.
pub(super) fn deliver_bus_outputs(
    buses: &mut [Bus],
    i: usize,
    frames: usize,
    mut stem_tap: Option<&mut [Vec<f32>; 2]>,
) {
    // Pre-fader send taps (post-insert signal in `sum_l`/`sum_r`).
    deliver_sends(buses, i, frames, true);
    // Post-fader sends and the masterSendRatio route to Master.
    deliver_sends(buses, i, frames, false);
    if let Some(tap) = stem_tap.as_deref_mut() {
        tap[0][..frames].fill(0.);
        tap[1][..frames].fill(0.);
    }
    route::process::deliver(buses, i, frames, stem_tap.as_deref_mut());
    if !buses[i].is_master {
        let master = buses.len() - 1;
        let (head, tail) = buses.split_at_mut(master);
        let bus = &mut head[i];
        let ratio = bus.master_send_ratio;
        match stem_tap {
            Some(tap) => {
                let [tap_l, tap_r] = tap;
                bus.master_delay.process_add(
                    &bus.out_l[..frames],
                    &bus.out_r[..frames],
                    ratio,
                    &mut tap_l[..frames],
                    &mut tap_r[..frames],
                );
                for n in 0..frames {
                    tail[0].sum_l[n] += tap_l[n];
                    tail[0].sum_r[n] += tap_r[n];
                }
            }
            None => {
                bus.master_delay.process_add(
                    &bus.out_l[..frames],
                    &bus.out_r[..frames],
                    ratio,
                    &mut tail[0].sum_l[..frames],
                    &mut tail[0].sum_r[..frames],
                );
            }
        }
    }
}

/// Deliver all sends of `buses[i]` for one tap point. Sidechain sends tap
/// post-insert/pre-fader by convention and feed only the destination's
/// detector buffers. RT-safe.
fn deliver_sends(buses: &mut [Bus], i: usize, frames: usize, pre_fader: bool) {
    let send_count = buses[i].sends.len();
    for k in 0..send_count {
        let slot_pre = buses[i].sends[k].pre_fader;
        let is_sidechain = buses[i].sends[k].sidechain;
        // Sidechain taps are always pre-fader (post-insert).
        if if is_sidechain {
            !pre_fader
        } else {
            slot_pre != pre_fader
        } {
            continue;
        }
        let dest = buses[i].sends[k].dest_index;
        debug_assert!(dest > i, "send destinations follow sources");
        let (head, tail) = buses.split_at_mut(dest);
        let bus = &mut head[i];
        let slot = &mut bus.sends[k];
        let (tap_l, tap_r) = if slot.pre_fader || slot.sidechain {
            (&bus.sum_l, &bus.sum_r)
        } else {
            (&bus.out_l, &bus.out_r)
        };
        let (out_l, out_r) = if slot.sidechain {
            (&mut tail[0].sc_l, &mut tail[0].sc_r)
        } else {
            (&mut tail[0].sum_l, &mut tail[0].sum_r)
        };
        slot.delay.process_add(
            &tap_l[..frames],
            &tap_r[..frames],
            slot.ratio,
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
    }
}
