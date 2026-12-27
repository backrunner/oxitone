//! AIFF/AIFC CHAN stores a big-endian Core Audio AudioChannelLayout.
//! Named layouts and description arrays retain the file's plane order.

use super::layout::{
    speaker, Order, CENTER as C, FRONT_LEFT as L, FRONT_RIGHT as R, LEFT as LS, RIGHT as RS, SUB,
};
use super::unsupported;
use oxitone_core::OxitoneError;

fn field(bytes: &[u8], at: usize) -> Result<u32, OxitoneError> {
    bytes
        .get(at..)
        .and_then(|s| s.first_chunk())
        .copied()
        .map(u32::from_be_bytes)
        .ok_or_else(|| unsupported("truncated AIFF channel layout"))
}

pub(super) fn parse(body: &[u8], count: usize) -> Result<Order, OxitoneError> {
    let tag = field(body, 0)?;
    let bitmap = field(body, 4)?;
    let descriptions = field(body, 8)? as usize;
    match tag {
        0 => {
            // AudioChannelDescription = label, flags, and three coordinates.
            if descriptions != count || body.len() < 12 + count * 20 {
                return Err(unsupported(
                    "AIFF channel descriptions do not match PCM planes",
                ));
            }
            let mut gains = Vec::with_capacity(count);
            for i in 0..count {
                let gain = match field(body, 12 + i * 20)? {
                    label @ 1..=18 => speaker(label - 1)?,
                    33 | 35 | 49 | 52 | 55 | 57 | 60 | 63 | 65 => LS,
                    34 | 36 | 51 | 54 | 56 | 58 | 61 | 64 | 66 => RS,
                    37 | 62 => SUB,
                    42 | 44 | 53 | 59 => C,
                    _ => return Err(unsupported("unsupported AIFF channel label")),
                };
                gains.push(gain);
            }
            Ok(Order::Explicit(gains))
        }
        0x0001_0000 if bitmap != 0 => {
            let mut gains = Vec::with_capacity(count);
            let mut mask = bitmap;
            while mask != 0 {
                let gain = match mask.trailing_zeros() {
                    bit @ 0..=17 => speaker(bit)?,
                    21 | 24 => LS,
                    23 | 26 => RS,
                    25 => C,
                    _ => return Err(unsupported("unsupported AIFF channel bitmap")),
                };
                gains.push(gain);
                mask &= mask - 1;
            }
            Ok(Order::Explicit(gains))
        }
        _ if usize::from(tag as u16) != count => {
            Err(unsupported("AIFF layout tag does not match PCM planes"))
        }
        _ => match tag >> 16 {
            100 if count == 1 => Ok(Order::Mask(0)),
            101..=106 if count == 2 => Ok(Order::Mask(0)),
            147 | 0xffff => Ok(Order::Mask(0)), // discrete / unspecified
            kind => Ok(Order::Explicit(named(kind)?.to_vec())),
        },
    }
}

// CoreAudioBaseTypes.h AudioChannelLayoutTag values. Positions with the same
// stereo gains share a row (e.g. rear left, side left and left surround).
fn named(kind: u32) -> Result<&'static [[f64; 2]], OxitoneError> {
    Ok(match kind {
        108 | 132 | 185 => &[L, R, LS, RS],
        109 | 118 | 216 => &[L, R, LS, RS, C],
        110 | 139 | 198 => &[L, R, LS, RS, C, C],
        111 => &[L, R, LS, RS, C, C, LS, RS],
        112 => &[L, R, LS, RS, LS, RS, LS, RS],
        113 | 131 => &[L, R, C],
        114 => &[C, L, R],
        115 | 197 => &[L, R, C, C],
        116 => &[C, L, R, C],
        117 | 186 => &[L, R, C, LS, RS],
        119 | 212 => &[L, C, R, LS, RS],
        120 => &[C, L, R, LS, RS],
        121 | 187 => &[L, R, C, SUB, LS, RS],
        122 | 217 => &[L, R, LS, RS, C, SUB],
        123 | 213 => &[L, C, R, LS, RS, SUB],
        124 => &[C, L, R, LS, RS, SUB],
        125 => &[L, R, C, SUB, LS, RS, C],
        126 | 128 | 189 | 194 | 205 => &[L, R, C, SUB, LS, RS, LS, RS],
        127 => &[C, LS, RS, L, R, LS, RS, SUB],
        129 => &[L, R, LS, RS, C, SUB, LS, RS],
        133 => &[L, R, SUB],
        134 => &[L, R, SUB, C],
        135 => &[L, R, SUB, LS, RS],
        136 | 153 => &[L, R, C, SUB],
        137 => &[L, R, C, SUB, C],
        138 => &[L, R, LS, RS, SUB],
        140 | 148 => &[L, R, LS, RS, C, LS, RS],
        141 | 171 => &[C, L, R, LS, RS, C],
        142 | 174 => &[C, L, R, LS, RS, C, SUB],
        143 => &[C, L, R, LS, RS, LS, RS],
        144 => &[C, L, R, LS, RS, LS, RS, C],
        145 => &[L, R, C, C, LS, RS, LS, RS, LS, RS, LS, RS, C, C, SUB, SUB],
        149 => &[C, SUB],
        150 => &[L, C, R],
        151 => &[L, C, R, C],
        152 => &[L, C, R, SUB],
        154 => &[L, C, R, C, SUB],
        155 => &[L, C, R, LS, RS, C],
        156 => &[L, C, R, LS, RS, LS, RS],
        157..=159 => &[L, C, R, LS, RS, SUB, C],
        160..=164 => &[L, C, R, LS, RS, SUB, LS, RS],
        165..=167 => &[L, C, R, LS, RS, SUB, C, C],
        168 => &[C, L, R, SUB],
        169 => &[C, L, R, C, SUB],
        170 => &[LS, RS, L, R, LS, RS],
        172 => &[C, C, L, R, LS, RS],
        173 => &[LS, RS, L, R, LS, RS, SUB],
        175 => &[C, C, L, R, LS, RS, SUB],
        176 => &[LS, C, RS, L, R, LS, RS],
        177 => &[LS, C, RS, L, R, LS, RS, SUB],
        178 => &[LS, RS, L, R, LS, RS, LS, RS],
        179 => &[LS, C, RS, L, R, LS, C, RS],
        180 => &[LS, RS, L, R, LS, RS, LS, RS, SUB],
        181 => &[LS, C, RS, L, R, LS, C, RS, SUB],
        182 => &[C, L, R, LS, RS, SUB, C],
        183 => &[C, L, R, LS, RS, LS, RS, SUB],
        184 => &[C, L, R, LS, RS, SUB, LS, RS],
        188 => &[L, R, C, SUB, C, LS, RS],
        192 | 210 => &[L, R, C, SUB, LS, RS, LS, RS, LS, RS, LS, RS],
        193 => &[L, R, C, SUB, LS, RS, LS, RS, LS, RS, LS, RS, LS, RS, LS, RS],
        195 | 196 | 207 => &[L, R, C, SUB, LS, RS, LS, RS, LS, RS],
        199 | 218 => &[L, R, LS, RS, C, C, SUB],
        200 => &[L, C, R, LS, C, RS, SUB],
        201 | 219 => &[L, R, LS, RS, LS, RS, C, SUB],
        202 => &[L, R, LS, RS, LS, RS, C, SUB, LS, RS, LS, RS],
        203 => &[L, R, LS, RS, LS, RS, C, SUB, LS, RS, LS, RS, LS, RS],
        204 => &[
            LS, RS, C, SUB, LS, RS, L, R, C, SUB, LS, RS, LS, RS, C, C, LS, RS, LS, RS, C, C, LS,
            RS,
        ],
        206 => &[L, R, C, SUB, LS, RS, SUB, LS, RS, LS, RS, C],
        208 => &[L, R, C, SUB, LS, RS, LS, RS, C, LS, RS, C],
        209 => &[L, R, C, SUB, LS, RS, LS, RS, LS, RS, C, LS, RS, C],
        211 => &[L, R, C, SUB, LS, RS, LS, RS, LS, RS, LS, RS, LS, RS],
        214 => &[L, C, R, LS, RS, C, SUB],
        215 => &[L, C, R, LS, RS, LS, RS, SUB],
        _ => return Err(unsupported("unsupported AIFF channel layout tag")),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/decode/aiff_layout.rs"]
mod tests;
