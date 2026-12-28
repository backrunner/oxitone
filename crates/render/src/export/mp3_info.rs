//! A metadata frame for CBR rates too small for LAME's own gapless tag.
//! Keep the requested audio frames intact. Only this first frame needs room
//! for the MPEG header, stereo side information and a full Info/LAME tag.

use std::path::Path;

use oxitone_core::OxitoneError;

use super::atomic::io_err;

const TAG_BYTES: u32 = 120 + 36;
// LAME's ENCDELAY. The decoder accounts for its own synthesis delay.
const ENCODER_DELAY: u64 = 576;

pub(super) struct LowRateInfo {
    kbps: u32,
    samples_per_frame: u32,
    frame_bytes: u32,
    info_bytes: u32,
    info_index: u8,
    header: [u8; 4],
    position: u32,
    pad: u32,
    frames: u64,
    bytes: u64,
    crc: u16,
}

impl LowRateInfo {
    pub(super) fn new(rate: u32, kbps: u32) -> Option<Self> {
        // MPEG-1, MPEG-2 and MPEG-2.5 respectively. Each choice fits a
        // complete tag even at the highest clock of the corresponding family.
        let (samples_per_frame, offset, info_kbps, info_index) = match rate {
            32_000 | 44_100 | 48_000 => (1152, 36, 64, 5),
            16_000 | 22_050 | 24_000 => (576, 21, 64, 8),
            8_000 | 11_025 | 12_000 => (576, 21, 32, 4),
            _ => return None,
        };
        let packet = |k| samples_per_frame * 125 * k / rate;
        let frame_bytes = packet(kbps);
        if frame_bytes >= offset + TAG_BYTES {
            return None;
        }
        Some(Self {
            kbps,
            samples_per_frame,
            frame_bytes,
            info_bytes: packet(info_kbps),
            info_index,
            header: [0; 4],
            position: 0,
            pad: 0,
            frames: 0,
            bytes: 0,
            crc: 0,
        })
    }

    pub(super) fn reserved(&self) -> u64 {
        u64::from(self.info_bytes)
    }

    /// Count real audio packets, including padding slots, across arbitrary
    /// encoder write boundaries. No scan for sync words inside compressed data.
    pub(super) fn observe(&mut self, data: &[u8], path: &Path) -> Result<(), OxitoneError> {
        for &byte in data {
            if self.position < 4 {
                self.header[self.position as usize] = byte;
                if self.position == 2 {
                    if self.header[0] != 0xff || self.header[1] & 0xe7 != 0xe3 {
                        return Err(io_err(path, "invalid MP3 frame boundary"));
                    }
                    self.pad = u32::from((byte >> 1) & 1);
                }
            }
            self.position += 1;
            if self.position == self.frame_bytes + self.pad {
                self.frames += 1;
                self.position = 0;
            }
        }
        self.crc = update_crc(self.crc, data);
        self.bytes += data.len() as u64;
        Ok(())
    }

    pub(super) fn finish(self, samples: u64, path: &Path) -> Result<Vec<u8>, OxitoneError> {
        let overflow = || io_err(path, "MP3 exceeds the Info tag counter range");
        let count = u32::try_from(self.frames).map_err(|_| overflow())?;
        let length = u32::try_from(self.bytes + self.reserved()).map_err(|_| overflow())?;
        let delay = ENCODER_DELAY;
        let padding = (self.frames * u64::from(self.samples_per_frame))
            .checked_sub(samples)
            .and_then(|n| n.checked_sub(delay))
            .filter(|&n| (576..=4095).contains(&n));
        let Some(padding) = padding.filter(|_| self.position == 0) else {
            return Err(io_err(
                path,
                "inconsistent MP3 frame count or gapless padding",
            ));
        };
        let mut frame = vec![0; self.info_bytes as usize];
        frame[..4].copy_from_slice(&self.header);
        // Keep the sample clock and joint stereo, clear padding and the
        // packet-specific joint-stereo mode extension in the silent frame.
        frame[2] = self.info_index << 4 | (frame[2] & 0x0c);
        frame[3] &= !0x30;
        let offset = if self.samples_per_frame == 1152 {
            36
        } else {
            21
        };
        let tag = &mut frame[offset..];
        tag[..4].copy_from_slice(b"Info");
        tag[4..8].copy_from_slice(&15u32.to_be_bytes());
        tag[8..12].copy_from_slice(&count.to_be_bytes());
        tag[12..16].copy_from_slice(&length.to_be_bytes());
        // Constant rate, so the audio byte offsets are linear in time.
        for (i, entry) in tag[16..116].iter_mut().enumerate().skip(1) {
            let offset = self.reserved() + self.bytes * i as u64 / 100;
            *entry = (offset * 256 / u64::from(length)) as u8;
        }
        let lame = &mut tag[120..156];
        lame[..4].copy_from_slice(b"LAME");
        for (dst, src) in lame[4..9]
            .iter_mut()
            .zip(mp3lame_encoder::mp3lame_version().bytes())
        {
            *dst = src;
        }
        lame[9] = 1; // CBR
        lame[20] = self.kbps as u8;
        let trim = ((delay << 12) | padding) as u32;
        lame[21..24].copy_from_slice(&trim.to_be_bytes()[1..]);
        lame[28..32].copy_from_slice(&length.to_be_bytes());
        lame[32..34].copy_from_slice(&self.crc.to_be_bytes());
        let end = offset + 154;
        let tag_crc = update_crc(0, &frame[..end]);
        frame[end..end + 2].copy_from_slice(&tag_crc.to_be_bytes());
        Ok(frame)
    }
}

// CRC-16/ARC covers the audio bytes and, separately, the tag before its CRC.
fn update_crc(mut crc: u16, data: &[u8]) -> u16 {
    for &b in data {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xa001
            };
        }
    }
    crc
}

#[cfg(test)]
#[path = "../../tests/unit/export/mp3_info.rs"]
mod tests;
