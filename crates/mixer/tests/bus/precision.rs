//! A weak source between two equal and opposite full-level sources must
//! survive every summing point, including a compensated path.
use crate::common::{effect, plain, registry, send, BLOCK, SR};
use oxitone_mixer::{ChannelInput, MixerEngine};

const QUIET: f32 = 1.0 / 67_108_864.0;

fn cancellation(mut engine: MixerEngine, dest: [&str; 3], with_stems: bool, gain: f32) {
    let latency = engine.graph_latency_frames() as usize;
    engine.enable_stem_taps(with_stems);
    let (mut left, mut right) = ([0.; BLOCK], [0.; BLOCK]);
    let samples = [[1.; BLOCK], [QUIET; BLOCK], [-1.; BLOCK]];
    let input = [0, 1, 2].map(|i| ChannelInput {
        bus_id: dest[i],
        left: &samples[i],
        right: &samples[2 - i],
    });
    engine.process_block(&input, &mut left, &mut right);
    assert!(latency < BLOCK);
    for plane in [left, right] {
        assert!(plane[..latency].iter().all(|x| *x == 0.));
        for x in &plane[latency..] {
            assert_eq!(*x, QUIET * gain, "latency={latency} taps={with_stems}");
        }
    }
}

#[test]
fn wide_sum_survives_direct_channel_cancellation() {
    let engine = MixerEngine::build(SR, BLOCK as u32, &[plain("a")], &registry()).unwrap();
    cancellation(engine, ["a"; 3], false, 1.);
}

#[test]
fn master_sum_preserves_quiet_buses_with_and_without_stems() {
    for taps in [false, true] {
        let mut buses = [plain("a"), plain("b"), plain("c")];
        for bus in &mut buses {
            bus.master_send_ratio = Some(0.75);
        }
        let engine = MixerEngine::build(SR, BLOCK as u32, &buses, &registry()).unwrap();
        cancellation(engine, ["a", "b", "c"], taps, 0.75);
    }
}

#[test]
fn pre_and_post_fader_sends_sum_before_the_destination_narrows() {
    for pre in [true, false] {
        let mut buses = [plain("a"), plain("b"), plain("c"), plain("dest")];
        for bus in &mut buses[..3] {
            bus.master_send_ratio = Some(0.);
            bus.sends.push(send("dest", 1., pre, false));
        }
        let engine = MixerEngine::build(SR, BLOCK as u32, &buses, &registry()).unwrap();
        cancellation(engine, ["a", "b", "c"], true, 1.);
    }
}

#[test]
fn delayed_channel_sum_can_cancel_a_later_send() {
    let mut buses = [plain("a"), plain("b"), plain("dest")];
    buses[0]
        .inserts
        .push(effect("oxitone.clipper", &[("driveDb", 0.)]));
    for bus in &mut buses[..2] {
        bus.master_send_ratio = Some(0.);
        bus.sends.push(send("dest", 1., false, false));
    }
    let engine = MixerEngine::build(SR, BLOCK as u32, &buses, &registry()).unwrap();
    assert_eq!(engine.graph_latency_frames(), 72);
    cancellation(engine, ["dest", "dest", "b"], false, 1.);
}

#[test]
fn missing_inputs_clear_the_full_block_and_flush_delayed_audio_once() {
    for taps in [false, true] {
        for delayed in [false, true] {
            let mut buses = [plain("silent"), plain("dest")];
            if delayed {
                buses[0]
                    .inserts
                    .push(effect("oxitone.clipper", &[("driveDb", 0.)]));
                buses[0].master_send_ratio = Some(0.);
                buses[0].sends.push(send("dest", 1., false, false));
            }
            let mut engine = MixerEngine::build(SR, BLOCK as u32, &buses, &registry()).unwrap();
            engine.enable_stem_taps(taps);
            let delay = engine.graph_latency_frames() as usize;
            let mut offset = 0;
            for frames in [BLOCK, 17, 0, 7, BLOCK - 1, BLOCK] {
                let mut l = [9.; BLOCK];
                let mut r = [9.; BLOCK];
                let src = [ChannelInput {
                    bus_id: "dest",
                    left: &[QUIET; BLOCK],
                    right: &[-QUIET; BLOCK],
                }];
                engine.process_block(
                    if offset < BLOCK + 17 { &src } else { &[] },
                    &mut l[..frames],
                    &mut r[..frames],
                );
                for n in 0..frames {
                    let active = (delay..delay + BLOCK + 17).contains(&(offset + n));
                    let expected = if active { QUIET } else { 0. };
                    assert_eq!((l[n], r[n]), (expected, -expected), "frame {}", offset + n);
                }
                offset += frames;
            }
        }
    }
}
