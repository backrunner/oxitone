use super::*;
use crate::flp::arrangement::decode_playlist_items;
use crate::flp::event_ids::CHAN_TYPE_SAMPLER;
use crate::flp::raw::RawFlpChannel;

fn params(words: [u32; 4]) -> Vec<u8> {
    let mut bytes = vec![0; TIME_OFFSET];
    bytes.extend(words.into_iter().flat_map(u32::to_le_bytes));
    bytes
}

fn stretched(time: f64, pitch_cents: i32, mode: i32) -> RawFlpStretch {
    RawFlpStretch {
        time,
        pitch_cents,
        multiplier: 0,
        mode,
    }
}

#[test]
fn time_is_an_integer_before_fl_25_and_a_float_since() {
    let time = |bits| {
        decode_channel_stretch(&params([bits, 0, 0, 5]))
            .unwrap()
            .time
    };
    assert_eq!(time(768), 768.0);
    assert_eq!(time(768.5f32.to_bits()), 768.5);
    for unusable in [0.0, -4.0, f32::NAN, f32::INFINITY, f32::MAX] {
        assert_eq!(time(unusable.to_bits()), 0.0);
    }
}

#[test]
fn the_other_knobs_follow_time() {
    let bytes = params([768, -150i32 as u32, 7, -1i32 as u32]);
    let expected = RawFlpStretch {
        time: 768.0,
        pitch_cents: -150,
        multiplier: 7,
        mode: -1,
    };
    assert_eq!(decode_channel_stretch(&bytes), Some(expected));
    assert_eq!(decode_channel_stretch(&bytes[..108]), None);
}

#[test]
fn a_clip_multiplies_its_channel_stretch() {
    assert_eq!(stretched(0.0, 0, 5).for_clip(1.0, 96), None);
    let length = |time, factor| stretched(time, 0, 5).for_clip(factor, 96).unwrap().length;
    assert_eq!(length(768.0, 1.0), ContentLength::Beats(4.0));
    assert_eq!(length(768.0, 0.5), ContentLength::Beats(2.0));
    assert_eq!(length(0.0, 0.5), ContentLength::Native(0.5));
}

#[test]
fn only_an_unpitched_resample_plays_like_tape() {
    let resample = |cents, mode| {
        stretched(768.0, cents, mode)
            .for_clip(1.0, 96)
            .unwrap()
            .resample
    };
    assert!(resample(0, 0));
    assert!(!resample(0, 5));
    assert!(!resample(300, 0));
}

#[test]
fn fl_25_records_store_the_factor_of_each_clip() {
    let record = |factor: f64| {
        let mut bytes = [0u8; 80];
        bytes[4..6].copy_from_slice(&0x5000u16.to_le_bytes());
        bytes[8..12].copy_from_slice(&384u32.to_le_bytes());
        bytes[64..72].copy_from_slice(&factor.to_le_bytes());
        bytes
    };
    let bytes = [record(1.0), record(0.5), record(0.0), record(f64::NAN)].concat();
    let items = decode_playlist_items(&bytes, true, true).unwrap();
    let factors: Vec<f64> = items.iter().map(|item| item.stretch_factor).collect();
    assert_eq!(factors, [1.0, 0.5, 1.0, 1.0]);
}

#[test]
fn settings_that_are_not_imported_are_reported() {
    let channel = |index, chan_type, stretch| {
        let mut channel = RawFlpChannel::new(index);
        channel.chan_type = chan_type;
        channel.sample_path = Some("loop.wav".to_string());
        channel.stretch = stretch;
        (index, channel)
    };
    let multiplied = RawFlpStretch {
        multiplier: 1,
        ..Default::default()
    };
    let mut raw = RawFlpProject::new(96);
    raw.channels.extend([
        channel(0, CHAN_TYPE_AUDIO_CLIP, multiplied),
        channel(1, CHAN_TYPE_AUDIO_CLIP, stretched(768.0, 0, 5)),
        channel(2, CHAN_TYPE_SAMPLER, stretched(768.0, 0, 5)),
        channel(3, CHAN_TYPE_SAMPLER, stretched(0.0, 0, 5)),
    ]);
    let mut diagnostics = DiagnosticCollector::default();
    report_unsupported_stretch(&raw, &mut diagnostics);
    let codes: Vec<&str> = diagnostics
        .items()
        .iter()
        .map(|d| d.code.as_str())
        .collect();
    assert_eq!(
        codes,
        [
            "FLP_STRETCH_MULTIPLIER_IGNORED",
            "FLP_SAMPLER_STRETCH_IGNORED"
        ]
    );
}
