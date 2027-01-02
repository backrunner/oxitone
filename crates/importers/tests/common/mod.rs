//! Clean-room synthetic FLP, WAV, and ZIP loop package builders matching real FL Studio 20–26
//! binary layouts (zero copyrighted files).

#[allow(dead_code)]
pub mod clips_flp;
#[allow(dead_code)]
pub mod listen;

use std::io::Write;

use crc32fast::Hasher as Crc32;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use oxitone_importers::flp::automation::{pack_channel_param, pack_mixer_param, LINK_TARGET_TEMPO};
use oxitone_importers::flp::event_ids::*;

pub fn push_varint(buf: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n & 0x7F) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        buf.push(b);
        if n == 0 {
            break;
        }
    }
}

pub fn push_data(buf: &mut Vec<u8>, id: u8, payload: &[u8]) {
    buf.push(id);
    push_varint(buf, payload.len());
    buf.extend_from_slice(payload);
}

pub fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

pub fn wrap_flp(ppq: u16, dt: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(FLHD_MAGIC);
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&ppq.to_le_bytes());
    out.extend_from_slice(FLDT_MAGIC);
    out.extend_from_slice(&(dt.len() as u32).to_le_bytes());
    out.extend_from_slice(dt);
    out
}

/// Generate a short deterministic 48 kHz mono 16-bit PCM sine-burst WAV (kick/blip).
pub fn make_sine_wav(freq_hz: f64, frames: usize) -> Vec<u8> {
    let sample_rate = 48_000u32;
    let data_bytes = (frames * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..frames {
        let t = i as f64 / f64::from(sample_rate);
        let env = (-t * 25.0).exp();
        let s = (2.0 * std::f64::consts::PI * freq_hz * t).sin() * env * 0.7;
        let pcm = (s * 32_767.0).round().clamp(-32_768.0, 32_767.0) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

/// Build a full synthetic FL 21 project using real FL binary layouts (`ev 235` routing,
/// `ev 236` flags, `ev 225` init events, `ev 227` links, `ev 234` 21B automation, `ev 98` FX slots,
/// `ev 213` 3x Osc + Fruity Parametric EQ 2 + Fruity Reeverb 2 params).
pub fn make_full_synthetic_flp(sample_ref_path: &str, with_playlist: bool) -> Vec<u8> {
    let mut dt = Vec::new();
    push_data(&mut dt, EV_VERSION, b"21.2.3.4004\0");
    push_data(&mut dt, EV_TITLE, &utf16z("Synthetic Horizon"));
    dt.push(EV_FINE_TEMPO);
    dt.extend_from_slice(&124_000u32.to_le_bytes());
    dt.extend_from_slice(&[EV_TIME_SIG_NUM, 4, EV_TIME_SIG_DEN, 4]);

    // Channel 0: Sampler (Kick) -> Insert 1
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&0u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_SAMPLER, EV_MIX_SLICE_NUM, 1]);
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Kick 01"));
    push_data(&mut dt, EV_SAMPLE_FILENAME, &utf16z(sample_ref_path));

    // Channel 1: 3x Osc Synth (Lead) -> Insert 2 with real 92-byte 3x Osc params
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&1u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_GENERATOR, EV_MIX_SLICE_NUM, 2]);
    push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z("3x Osc"));
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Lead Pluck"));
    push_data(&mut dt, EV_PLUGIN_PARAMS, &make_3x_osc_params());

    // Channel 2: AudioClip -> Insert 1
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&2u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUDIO_CLIP, EV_MIX_SLICE_NUM, 1]);
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Intro Blip"));
    push_data(&mut dt, EV_SAMPLE_FILENAME, &utf16z(sample_ref_path));

    // Channel 3: Automation Clip -> Tempo
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&3u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUTOMATION]);
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Tempo Curve"));
    push_data(
        &mut dt,
        EV_AUTOMATION_CHANNELS,
        &make_auto_curve(0.45, 0.55),
    );

    // Channel 4: Automation Clip -> Lead channel level
    dt.push(EV_NEW_CHAN);
    dt.extend_from_slice(&4u16.to_le_bytes());
    dt.extend_from_slice(&[EV_CHAN_TYPE, CHAN_TYPE_AUTOMATION]);
    push_data(&mut dt, EV_DISPLAY_NAME, &utf16z("Lead Swell"));
    push_data(&mut dt, EV_AUTOMATION_CHANNELS, &make_auto_curve(0.3, 0.9));

    // Real 20-byte `ev 227` automation links
    push_data(
        &mut dt,
        EV_AUTOMATION_LINK,
        &make_ev227(3, LINK_TARGET_TEMPO),
    );
    push_data(
        &mut dt,
        EV_AUTOMATION_LINK,
        &make_ev227(4, pack_channel_param(1, 0)),
    );

    // Real `ev 225` init events: Insert 1 -> Insert 2 send level = 0 (FL sidechain!)
    let mut init_events = Vec::new();
    init_events.extend_from_slice(&0u32.to_le_bytes());
    init_events.extend_from_slice(
        &pack_mixer_param(MIXER_HI_BASE_FL20, 1, 0, MIXER_LO_SEND_BASE + 2).to_le_bytes(),
    );
    init_events.extend_from_slice(&0i32.to_le_bytes());
    push_data(&mut dt, EV_INIT_EVENTS, &init_events);

    // Mixer inserts: 0 (Master), 1 (Kick -> Master + sidechain to 2), 2 (Lead -> Master, PEQ2 + Reeverb 2)
    let flags_enabled = make_insert_flags(0x004C);
    push_data(&mut dt, EV_INSERT_NAME, &utf16z("Master"));
    push_data(&mut dt, EV_INSERT_FLAGS, &flags_enabled);
    push_data(&mut dt, EV_INSERT_ROUTING, &[0u8, 0, 0, 0]);

    push_data(&mut dt, EV_INSERT_NAME, &utf16z("Kick Bus"));
    push_data(&mut dt, EV_INSERT_FLAGS, &flags_enabled);
    push_data(&mut dt, EV_INSERT_ROUTING, &[1u8, 0, 1, 0]);

    push_data(&mut dt, EV_INSERT_NAME, &utf16z("Lead Bus"));
    push_data(&mut dt, EV_INSERT_FLAGS, &flags_enabled);
    push_data(
        &mut dt,
        EV_DEF_PLUGIN_NAME,
        &utf16z("Fruity Parametric EQ 2"),
    );
    push_data(&mut dt, EV_PLUGIN_PARAMS, &make_peq2_params());
    dt.push(EV_FX_SLOT_NUM);
    dt.extend_from_slice(&0u16.to_le_bytes());
    push_data(&mut dt, EV_DEF_PLUGIN_NAME, &utf16z("Fruity Reeverb 2"));
    dt.push(EV_FX_SLOT_NUM);
    dt.extend_from_slice(&1u16.to_le_bytes());
    push_data(&mut dt, EV_INSERT_ROUTING, &[1u8, 0, 0, 0]);

    // Pattern 1: multi-channel composite (Kick on ch 0 + Lead chord on ch 1, including triplet)
    dt.push(EV_NEW_PAT);
    dt.extend_from_slice(&1u16.to_le_bytes());
    push_data(&mut dt, EV_PAT_NAME, &utf16z("Drop Groove"));
    let mut notes = Vec::new();
    push_note(&mut notes, 0, 0, 48, 60, 115);
    push_note(&mut notes, 96, 0, 48, 60, 110);
    push_note(&mut notes, 0, 1, 96, 64, 100);
    push_note(&mut notes, 32, 1, 64, 67, 96);
    push_data(&mut dt, EV_PATTERN_NOTES, &notes);

    if with_playlist {
        dt.push(EV_NEW_ARRANGEMENT);
        dt.extend_from_slice(&0u16.to_le_bytes());
        push_data(&mut dt, EV_ARRANGEMENT_NAME, &utf16z("Main"));

        dt.push(EV_TIME_MARKER_TIME);
        dt.extend_from_slice(&0u32.to_le_bytes());
        push_data(&mut dt, EV_TIME_MARKER_NAME, &utf16z("Intro"));

        let mut tr1 = Vec::new();
        tr1.extend_from_slice(&1u32.to_le_bytes());
        tr1.extend_from_slice(&[0u8; 8]);
        tr1.push(1);
        push_data(&mut dt, EV_PLAYLIST_TRACK_INFO, &tr1);
        push_data(&mut dt, EV_PLAYLIST_TRACK_NAME, &utf16z("Groove Track"));

        let mut items = Vec::new();
        push_pl_item(&mut items, 0, 20480, 20481, 384, 500, 0, -1);
        push_pl_item(&mut items, 0, 20480, 2, 192, 499, 0, -1);
        push_pl_item(&mut items, 0, 20480, 3, 384, 498, 0, -1);
        push_pl_item(&mut items, 0, 20480, 4, 384, 497, 0, -1);
        push_data(&mut dt, EV_PLAYLIST_ITEMS, &items);
    }

    wrap_flp(96, &dt)
}

pub fn make_insert_flags(flags: u32) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[4..8].copy_from_slice(&flags.to_le_bytes());
    b
}

pub fn make_ev227(ch_idx: u16, param_id: u32) -> [u8; 20] {
    let mut b = [0u8; 20];
    b[2..4].copy_from_slice(&ch_idx.to_le_bytes());
    b[8..12].copy_from_slice(&param_id.to_le_bytes());
    b
}

fn make_3x_osc_params() -> Vec<u8> {
    // Saw on osc1 (0), Square on osc2 (-12st, vol=64), Sine on osc3 (-24st, vol=32)
    let vals: [i32; 23] = [
        12, 3, 0, 0, 0, 0, 8, 64, 2, 0, -12, 0, 0, 0, 32, 0, 0, -24, 0, 0, 0, 0, 0,
    ];
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn make_peq2_params() -> Vec<u8> {
    // 7-band EQ2 with +2.5 dB low shelf @ band 1 and -3.0 dB peak @ band 4
    let vals: [i32; 29] = [
        8, 250, 0, 0, -300, 0, 0, 150, 10923, 18204, 25486, 32768, 40050, 47332, 54613, 40124,
        25412, 25412, 25412, 25412, 25412, 40124, 5, 6, 6, 6, 6, 6, 7,
    ];
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub fn push_note(buf: &mut Vec<u8>, pos: u32, rack: u16, dur: u32, key: u16, vel: u8) {
    buf.extend_from_slice(&pos.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&rack.to_le_bytes());
    buf.extend_from_slice(&dur.to_le_bytes());
    buf.extend_from_slice(&key.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&[120, 0, 64, 0, 64, vel, 128, 128]);
}

#[allow(clippy::too_many_arguments)]
fn push_pl_item(
    buf: &mut Vec<u8>,
    pos: u32,
    pat_base: u16,
    item_idx: u16,
    len: u32,
    track: i32,
    flags: u16,
    start_offset: i32,
) {
    buf.extend_from_slice(&pos.to_le_bytes());
    buf.extend_from_slice(&pat_base.to_le_bytes());
    buf.extend_from_slice(&item_idx.to_le_bytes());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&track.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&flags.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&start_offset.to_le_bytes());
    buf.extend_from_slice(&(-1i32).to_le_bytes());
}

fn make_auto_curve(v0: f64, v1: f64) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&64u32.to_le_bytes());
    b.push(0);
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(&3u32.to_le_bytes());
    b.extend_from_slice(&2u32.to_le_bytes());
    // Point 0 at beat 0
    b.extend_from_slice(&0.0f64.to_le_bytes());
    b.extend_from_slice(&v0.to_le_bytes());
    b.extend_from_slice(&0.0f32.to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0]);
    // Point 1 at +4 beats, reached with gentle positive tension (curve mode, 0, 0, tension sign)
    b.extend_from_slice(&4.0f64.to_le_bytes());
    b.extend_from_slice(&v1.to_le_bytes());
    b.extend_from_slice(&0.25f32.to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 1]);
    b.extend_from_slice(&[0u8; 112]);
    b
}

/// Pack named byte payloads into a valid Deflate ZIP archive.
pub fn build_deflate_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let local_offset = out.len() as u32;
        let mut crc = Crc32::new();
        crc.update(data);
        let crc_val = crc.finalize();
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        let compressed = enc.finish().unwrap();
        let nb = name.as_bytes();

        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&crc_val.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&compressed);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&crc_val.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
