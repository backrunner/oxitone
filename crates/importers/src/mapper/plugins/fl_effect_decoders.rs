//! Clean-room binary `EV_PLUGIN_PARAMS` (213) decoders for FL Studio native effects.

use std::collections::BTreeMap;

use oxitone_core::wire::EffectRef;

pub(super) fn opt_mix(mix: f64) -> Option<f64> {
    let c = mix.clamp(0.0, 1.0);
    if (c - 1.0).abs() < 1e-4 {
        None
    } else {
        Some(c)
    }
}

pub(super) fn make_fx(
    plugin_id: &str,
    parameters: BTreeMap<String, f64>,
    mix: Option<f64>,
    bypass: Option<bool>,
) -> EffectRef {
    EffectRef {
        instance_id: None,
        plugin_id: plugin_id.to_string(),
        plugin_version: "1.0.0".to_string(),
        parameters,
        resources: None,
        state: None,
        bypass,
        mix,
    }
}

fn read_i32(bytes: &[u8], idx: usize) -> Option<i32> {
    let off = idx.checked_mul(4)?;
    let slice = bytes.get(off..off + 4)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Decode `Fruity Parametric EQ 2` 7-band parameters into 1 (or 2 chained) `oxitone.eq` instances.
pub(super) fn decode_peq2(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<Vec<EffectRef>> {
    if bytes.len() < 29 * 4 {
        return None;
    }
    let mut low_shelf: Option<(f64, f64)> = None;
    let mut high_shelf: Option<(f64, f64)> = None;
    let mut peaks: Vec<(f64, f64, f64)> = Vec::new();

    for b in 0..7 {
        let gain_db = (f64::from(read_i32(bytes, 1 + b)?) / 100.0).clamp(-24.0, 24.0);
        let raw_freq = (f64::from(read_i32(bytes, 8 + b)?) / 65_536.0).clamp(0.0, 1.0);
        let freq_hz = (20.0 * 1000.0f64.powf(raw_freq)).clamp(20.0, 20_000.0);
        let raw_bw = (f64::from(read_i32(bytes, 15 + b)?) / 65_536.0).clamp(0.01, 1.0);
        let q = (0.35 / raw_bw).clamp(0.1, 18.0);
        let kind = read_i32(bytes, 22 + b)?;
        if kind == 0 || gain_db.abs() < 0.05 {
            continue;
        }
        match kind {
            5 if low_shelf.is_none() => low_shelf = Some((freq_hz, gain_db)),
            7 if high_shelf.is_none() => high_shelf = Some((freq_hz, gain_db)),
            _ => peaks.push((freq_hz, q, gain_db)),
        }
    }

    let mut out = Vec::new();
    let mut p1 = BTreeMap::new();
    if let Some((f, g)) = low_shelf {
        p1.insert("band1.freqHz".into(), round2(f));
        p1.insert("band1.gainDb".into(), round2(g));
    }
    insert_peak(&mut p1, "band2", peaks.first());
    insert_peak(&mut p1, "band3", peaks.get(1));
    if let Some((f, g)) = high_shelf {
        p1.insert("band4.freqHz".into(), round2(f));
        p1.insert("band4.gainDb".into(), round2(g));
    }
    out.push(make_fx("oxitone.eq", p1, mix, bypass));

    if peaks.len() > 2 {
        let mut p2 = BTreeMap::new();
        insert_peak(&mut p2, "band2", peaks.get(2));
        insert_peak(&mut p2, "band3", peaks.get(3));
        out.push(make_fx("oxitone.eq", p2, mix, bypass));
    }
    Some(out)
}

fn insert_peak(map: &mut BTreeMap<String, f64>, band: &str, peak: Option<&(f64, f64, f64)>) {
    if let Some(&(f, q, g)) = peak {
        map.insert(format!("{band}.freqHz"), round2(f));
        map.insert(format!("{band}.q"), round2(q));
        map.insert(format!("{band}.gainDb"), round2(g));
    }
}

pub(super) fn decode_balance(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    let raw_pan = read_i32(bytes, 0)?;
    let raw_vol = read_i32(bytes, 1)?;
    let mut p = BTreeMap::new();
    let balance = (f64::from(raw_pan) / 128.0).clamp(-1.0, 1.0);
    let gain_db = if raw_vol <= 0 {
        -24.0
    } else {
        (20.0 * (f64::from(raw_vol) / 256.0).log10()).clamp(-24.0, 24.0)
    };
    if balance.abs() > 1e-3 {
        p.insert("balance".into(), round3(balance));
    }
    if gain_db.abs() > 0.05 {
        p.insert("gainDb".into(), round2(gain_db));
    }
    Some(make_fx("oxitone.balance", p, mix, bypass))
}

pub(super) fn decode_soft_clipper(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    let thresh = read_i32(bytes, 0)?.clamp(1, 127);
    let post = read_i32(bytes, 1)?.clamp(0, 160);
    let drive_db = (-20.0 * (f64::from(thresh) / 127.0).log10()).clamp(0.0, 36.0);
    let output_db = if post <= 0 {
        -24.0
    } else {
        (20.0 * (f64::from(post) / 128.0).log10()).clamp(-24.0, 12.0)
    };
    let mut p = BTreeMap::new();
    p.insert("mode".into(), 0.0);
    p.insert("driveDb".into(), round2(drive_db));
    if output_db.abs() > 0.05 {
        p.insert("outputDb".into(), round2(output_db));
    }
    Some(make_fx("oxitone.clipper", p, mix, bypass))
}

pub(super) fn decode_fast_dist(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    let pre = read_i32(bytes, 0)?;
    let kind = read_i32(bytes, 2)?;
    let internal_mix = (f64::from(read_i32(bytes, 3)?) / 128.0).clamp(0.0, 1.0);
    let post = read_i32(bytes, 4)?;
    let drive_db = ((f64::from(pre) / 128.0) * 14.0).clamp(0.0, 36.0);
    let output_db = if post <= 0 {
        -36.0
    } else {
        (20.0 * (f64::from(post) / 128.0).log10()).clamp(-36.0, 12.0)
    };
    let mut p = BTreeMap::new();
    p.insert("mode".into(), if kind == 1 { 1.0 } else { 0.0 });
    p.insert("driveDb".into(), round2(drive_db));
    p.insert("outputDb".into(), round2(output_db));
    let eff_mix = opt_mix(mix.unwrap_or(1.0) * internal_mix);
    Some(make_fx("oxitone.distortion", p, eff_mix, bypass))
}

pub(super) fn decode_stereo_enhancer(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    let raw_pan = read_i32(bytes, 0)?;
    let raw_vol = read_i32(bytes, 1)?;
    let raw_sep = read_i32(bytes, 2)?;
    let phase_inv = read_i32(bytes, 5)?;
    let mut p = BTreeMap::new();
    let pan = (f64::from(raw_pan) / 128.0).clamp(-1.0, 1.0);
    let gain_db = if raw_vol <= 0 {
        -24.0
    } else {
        (20.0 * (f64::from(raw_vol) / 256.0).log10()).clamp(-24.0, 24.0)
    };
    let width = (1.0 - f64::from(raw_sep) / 96.0).clamp(0.0, 2.0);
    if pan.abs() > 1e-3 {
        p.insert("balance".into(), round3(pan));
    }
    if gain_db.abs() > 0.05 {
        p.insert("gainDb".into(), round2(gain_db));
    }
    if (width - 1.0).abs() > 1e-3 {
        p.insert("width".into(), round3(width));
    }
    if phase_inv == 1 {
        p.insert("invertLeft".into(), 1.0);
    } else if phase_inv == 2 {
        p.insert("invertRight".into(), 1.0);
    }
    Some(make_fx("oxitone.balance", p, mix, bypass))
}

pub(super) fn decode_soundgoodizer(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    let mode = read_i32(bytes, 1)?.clamp(0, 3);
    let amount = (f64::from(read_i32(bytes, 2)?) / 1000.0).clamp(0.0, 1.0);
    let (low_g, mid_g, high_g) = match mode {
        0 => (2.0, 1.5, 2.5),
        1 => (1.5, 2.0, 1.0),
        2 => (3.0, 0.5, 2.0),
        _ => (1.0, 1.0, 3.0),
    };
    let mut p = BTreeMap::new();
    p.insert("depth".into(), round3(amount));
    p.insert("upwardDb".into(), 12.0);
    p.insert("downwardRatio".into(), 4.0);
    p.insert("lowGainDb".into(), low_g);
    p.insert("midGainDb".into(), mid_g);
    p.insert("highGainDb".into(), high_g);
    Some(make_fx("oxitone.multiband-dynamics", p, mix, bypass))
}

pub(super) fn decode_reeverb2(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    if bytes.len() < 13 * 4 {
        return None;
    }
    let raw_hc = read_i32(bytes, 0)?;
    // In Fruity Reeverb 2, High Cut == 0 means bypassed (full-range 20 kHz).
    let high_cut = if raw_hc <= 0 {
        20_000.0
    } else {
        f64::from(raw_hc).clamp(1000.0, 20_000.0)
    };
    let low_cut = f64::from(read_i32(bytes, 1)?).clamp(20.0, 2000.0);
    let predelay = f64::from(read_i32(bytes, 2)?).clamp(0.0, 100.0);
    let decay = (f64::from(read_i32(bytes, 7)?) / 10.0).clamp(0.1, 12.0);
    let dry = f64::from(read_i32(bytes, 11)?.max(0));
    let wet = f64::from(read_i32(bytes, 12)?.max(0));
    let internal_mix = if dry + wet > 0.0 {
        (wet / (dry + wet)).clamp(0.0, 1.0)
    } else {
        0.35
    };
    let mut p = BTreeMap::new();
    p.insert("decaySeconds".into(), round2(decay));
    p.insert("predelayMs".into(), round2(predelay));
    p.insert("highpassHz".into(), round2(low_cut));
    p.insert("lowpassHz".into(), round2(high_cut));
    let eff_mix = opt_mix(mix.unwrap_or(1.0) * internal_mix);
    Some(make_fx("oxitone.reverb", p, eff_mix, bypass))
}

pub(super) fn decode_delay2(
    bytes: &[u8],
    mix: Option<f64>,
    bypass: Option<bool>,
) -> Option<EffectRef> {
    if bytes.len() < 8 * 4 {
        return None;
    }
    let dry = f64::from(read_i32(bytes, 2)?.max(0));
    let fb_vol = f64::from(read_i32(bytes, 3)?.clamp(0, 128));
    let time_raw = f64::from(read_i32(bytes, 4)?.max(1));
    let fb_mode = read_i32(bytes, 6)?;
    let raw_cut = (f64::from(read_i32(bytes, 7)?) / 128.0).clamp(0.0, 1.0);
    let time_beats = (time_raw / 96.0).clamp(0.03125, 8.0);
    let feedback = (fb_vol / 128.0 * 0.9).clamp(0.0, 0.95);
    let filter_hz = (200.0 * 90.0f64.powf(raw_cut)).clamp(100.0, 18_000.0);
    let internal_mix = if dry > 0.0 { 0.35 } else { 1.0 };
    let mut p = BTreeMap::new();
    p.insert("timeBeats".into(), round3(time_beats));
    p.insert("feedback".into(), round3(feedback));
    p.insert("feedbackFilterHz".into(), round2(filter_hz));
    if fb_mode == 2 {
        p.insert("pingPong".into(), 1.0);
    }
    let eff_mix = opt_mix(mix.unwrap_or(1.0) * internal_mix);
    Some(make_fx("oxitone.delay", p, eff_mix, bypass))
}
