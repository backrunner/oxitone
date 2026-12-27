//! Sample-accurate trim for a selected MP4 audio track. Symphonia 0.6
//! supplies the decoded packets with no edit list applied.

use std::ops::Range;

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*bytes.get(at..)?.first_chunk()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(*bytes.get(at..)?.first_chunk()?))
}

// Visit only direct children of a known container. Never search encoded
// payloads, artwork or unrelated metadata for coincidental tag strings.
fn boxes(mut bytes: &[u8], name: [u8; 4]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || loop {
        let kind = bytes.get(4..8)?;
        let (header, size) = match u32_at(bytes, 0)? {
            0 => (8, bytes.len()),
            1 => (16, usize::try_from(u64_at(bytes, 8)?).ok()?),
            n => (8, n as usize),
        };
        let (atom, rest) = bytes.split_at_checked(size)?;
        let body = atom.get(header..)?;
        bytes = rest;
        if kind == name {
            return Some(body);
        }
    })
}

// mvhd timescale, tkhd track ID and mdhd timescale follow the creation
// and modification times, which are 64-bit in a version 1 full box.
fn header_field(body: &[u8]) -> Option<u32> {
    match body.first()? {
        0 => u32_at(body, 12),
        1 => u32_at(body, 20),
        _ => None,
    }
}

fn frames(ticks: u64, timescale: u32, sample_rate: u32) -> Option<usize> {
    let n = u128::from(ticks) * u128::from(sample_rate) + u128::from(timescale / 2);
    usize::try_from(n.checked_div(u128::from(timescale))?).ok()
}

// A single normal-speed media edit may follow a leading empty edit.
// Empty edits move the track on the movie timeline and carry no source PCM.
fn media_edit(list: &[u8]) -> Option<(u64, u64)> {
    let count = u32_at(list, 4)?;
    let mut pos = 8;
    let mut result = None;
    for _ in 0..count {
        let (duration, start, width) = match list.first()? {
            0 => (
                u64::from(u32_at(list, pos)?),
                i64::from(u32_at(list, pos + 4)? as i32),
                8,
            ),
            1 => (u64_at(list, pos)?, u64_at(list, pos + 8)? as i64, 16),
            _ => return None,
        };
        pos += width;
        let speed = u32_at(list, pos)?;
        pos += 4;
        if result.is_some() {
            return None;
        }
        if start != -1 {
            if speed != 0x0001_0000 || duration == 0 {
                return None;
            }
            result = Some((u64::try_from(start).ok()?, duration));
        }
    }
    result
}

// Apple's freeform tag carries exact PCM counts even when the movie uses
// a coarse timescale. Only accept a tag consistent with the decoded length.
fn apple_range(movie: &[u8], actual: usize) -> Option<Range<usize>> {
    let user = boxes(movie, *b"udta").next()?;
    let meta = boxes(user, *b"meta").next()?.get(4..)?;
    let tags = boxes(meta, *b"ilst").next()?;
    for item in boxes(tags, *b"----") {
        if boxes(item, *b"name").next().and_then(|b| b.get(4..)) != Some(b"iTunSMPB") {
            continue;
        }
        let data = boxes(item, *b"data").next()?.get(8..)?;
        let mut fields = std::str::from_utf8(data).ok()?.split_whitespace().skip(1);
        let mut read = || usize::from_str_radix(fields.next()?, 16).ok();
        let (delay, padding, length) = (read()?, read()?, read()?);
        if length == 0 || length > actual {
            return None;
        }
        let extra = actual - length;
        if extra == 0 || extra == padding {
            return Some(0..length);
        }
        if extra == delay || delay.checked_add(padding) == Some(extra) {
            return Some(delay..delay + length);
        }
    }
    None
}

fn track_range(movie: &[u8], track: &[u8], rate: u32, actual: usize) -> Option<Range<usize>> {
    let media = boxes(track, *b"mdia").next()?;
    let mdhd = boxes(media, *b"mdhd").next()?;
    let timescale = header_field(mdhd)?;
    let duration = if mdhd[0] == 0 {
        u64::from(u32_at(mdhd, 16)?)
    } else {
        u64_at(mdhd, 24)?
    };
    // Media duration includes priming. The final packet can be shorter
    // than the full codec block a decoder returns.
    let end = frames(duration, timescale, rate)
        .filter(|&n| n > 0)
        .unwrap_or(actual)
        .min(actual);
    let apple = apple_range(movie, actual);
    let edit = boxes(track, *b"edts")
        .next()
        .and_then(|edts| boxes(edts, *b"elst").next())
        .and_then(media_edit);
    let Some((offset, length)) = edit else {
        return apple.or(Some(0..end));
    };
    let movie_scale = header_field(boxes(movie, *b"mvhd").next()?)?;
    let start = frames(offset, timescale, rate)?;
    let count = frames(length, movie_scale, rate)?;
    if let Some(range) = apple {
        if (start == 0 && count >= end)
            || (start == range.start
                && count.abs_diff(range.len()) <= frames(1, movie_scale, rate)?.max(1))
        {
            return Some(range);
        }
    }
    if count == 0 || actual == count || start >= end {
        return None;
    }
    Some(start..end.min(start.saturating_add(count)))
}

pub(super) fn playable_frames(bytes: &[u8], id: u32, rate: u32, actual: usize) -> Range<usize> {
    let selected = boxes(bytes, *b"moov").find_map(|movie| {
        let track = boxes(movie, *b"trak")
            .find(|track| boxes(track, *b"tkhd").next().and_then(header_field) == Some(id))?;
        track_range(movie, track, rate, actual)
    });
    selected.unwrap_or(0..actual)
}

#[cfg(test)]
#[path = "../../tests/unit/decode/mp4.rs"]
mod tests;
