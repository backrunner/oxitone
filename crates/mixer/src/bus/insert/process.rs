//! One serial insert chain, with preallocated auxiliary buses and sample-aligned sidechain inputs.
use super::super::Bus;
use oxitone_core::OxitoneError;
use oxitone_dsp::gain_pan::mix_dry_wet;
use oxitone_graph::{
    execution::{Execution, ProcessPosition},
    ProcessContext,
};

pub(in crate::bus) fn process<E: Execution>(
    bus: &mut Bus,
    frames: usize,
    sample_rate: f64,
    position: &ProcessPosition,
) -> Result<(), OxitoneError> {
    let mut in_sum = true;
    for slot in &mut bus.inserts {
        if slot.passthrough {
            slot.pending.with_events(|_| Ok(()))?;
            if let Some(tap) = &slot.tap {
                if !tap.effective_bypass(slot.bypass) {
                    let (in_l, in_r) = if in_sum {
                        (&bus.sum_l[..frames], &bus.sum_r[..frames])
                    } else {
                        (&bus.work_l[..frames], &bus.work_r[..frames])
                    };
                    tap.capture(in_l, in_r);
                }
            }
            continue;
        }
        let (input_l, input_r, output_l, output_r) = if in_sum {
            (&bus.sum_l, &bus.sum_r, &mut bus.work_l, &mut bus.work_r)
        } else {
            (&bus.work_l, &bus.work_r, &mut bus.sum_l, &mut bus.sum_r)
        };
        for route in &mut slot.inputs {
            route.stage(slot.instance.as_mut(), frames)?;
        }
        if let Some(sidechain) = &mut slot.sidechain {
            sidechain.stage(&bus.detector, frames);
        }
        let sc = slot
            .sidechain
            .as_ref()
            .map(|sc| [&sc.aligned[0][..frames], &sc.aligned[1][..frames]]);
        slot.pending.with_events(|events| {
            let inputs = [&input_l[..frames], &input_r[..frames]];
            let mut outputs = [&mut output_l[..frames], &mut output_r[..frames]];
            let mut ctx = ProcessContext {
                frames,
                sample_rate,
                inputs: &inputs,
                outputs: &mut outputs,
                note_events: &[],
                parameter_events: events,
                sidechain: sc.as_ref().map(|sc| &sc[..]),
                transport: slot.transport,
            };
            E::process(slot.instance.as_mut(), &mut ctx, position)
        })?;
        for route in &mut slot.outputs {
            route.capture(slot.instance.as_ref(), frames)?;
        }
        let target_bypass = if slot.bypass { 0.0 } else { 1.0 };
        if slot.first_audio {
            slot.bypass_gain.set_target(target_bypass, 0);
            slot.bypass_target = target_bypass;
            if frames > 0 {
                slot.first_audio = false;
            }
        } else if (target_bypass - slot.bypass_target).abs() > 0.5 {
            slot.bypass_gain
                .set_target(target_bypass, slot.bypass_ramp_samples);
            slot.bypass_target = target_bypass;
        }
        if !slot.bypass
            && slot.bypass_gain.is_settled()
            && slot.mix.is_settled()
            && slot.mix.value_f64() >= 1.0
            && slot.dry_delay.delay_frames() == 0
            && slot.outputs.is_empty()
        {
            // Full-wet, zero-latency fast path: `output_l`/`output_r` already
            // hold the wet signal and no dry delay state needs updating.
            in_sum = !in_sum;
            continue;
        }
        slot.dry_l[..frames].fill(0.);
        slot.dry_r[..frames].fill(0.);
        slot.dry_delay.process_add(
            &input_l[..frames],
            &input_r[..frames],
            1.,
            &mut slot.dry_l[..frames],
            &mut slot.dry_r[..frames],
        );
        if slot.mix.is_settled() && slot.bypass_gain.is_settled() && slot.outputs.is_empty() {
            let mix = slot.mix.value_f64() * f64::from(slot.bypass_gain.value());
            if mix <= 0. {
                output_l[..frames].copy_from_slice(&slot.dry_l[..frames]);
                output_r[..frames].copy_from_slice(&slot.dry_r[..frames]);
            } else if mix < 1.0 {
                for n in 0..frames {
                    output_l[n] = mix_dry_wet(slot.dry_l[n], output_l[n], mix);
                    output_r[n] = mix_dry_wet(slot.dry_r[n], output_r[n], mix);
                }
            }
        } else {
            for n in 0..frames {
                let mix = slot.mix.next_f64() * slot.bypass_gain.next_f64();
                if mix <= 0. {
                    output_l[n] = slot.dry_l[n];
                    output_r[n] = slot.dry_r[n];
                    for route in &mut slot.outputs {
                        route.wet[0][n] = 0.;
                        route.wet[1][n] = 0.;
                    }
                } else {
                    output_l[n] = mix_dry_wet(slot.dry_l[n], output_l[n], mix);
                    output_r[n] = mix_dry_wet(slot.dry_r[n], output_r[n], mix);
                    for route in &mut slot.outputs {
                        route.wet[0][n] = (f64::from(route.wet[0][n]) * mix) as f32;
                        route.wet[1][n] = (f64::from(route.wet[1][n]) * mix) as f32;
                    }
                }
            }
        }
        for route in &mut slot.outputs {
            route.align(frames);
        }
        in_sum = !in_sum;
    }
    if !in_sum {
        bus.sum_l[..frames].copy_from_slice(&bus.work_l[..frames]);
        bus.sum_r[..frames].copy_from_slice(&bus.work_r[..frames]);
    }
    Ok(())
}
