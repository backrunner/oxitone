//! Shared native VBR stream for sample ranges and rendered mixes. Control thread only.

use std::io::{self, Cursor, Write};

use ogg::reading::PacketReader;
use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use oxivorbis::{Channels, Encoder, Options, Quality, SampleRate};

const BLOCK: usize = 2048;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// Encode planar mono or stereo f32 without an integer intermediate.
pub struct VorbisWriter<W> {
    sink: W,
    encoder: Encoder,
    channels: usize,
    interleaved: Vec<f32>,
    headers: Vec<u8>,
}

impl<W: Write> VorbisWriter<W> {
    /// Keep the public quality range -0.2..=1.0 on the oggenc -1..=10 scale.
    pub fn new(sink: W, rate: u32, channels: usize, quality: f32, serial: u32) -> io::Result<Self> {
        let rate = SampleRate::new(rate).ok_or_else(|| invalid("unsupported Vorbis rate"))?;
        let layout = match channels {
            1 => Channels::MONO,
            2 => Channels::STEREO,
            _ => return Err(invalid("Vorbis expects one or two channels")),
        };
        let scale = if quality < 0.0 { 5.0 } else { 10.0 };
        let quality = Quality::new(quality * scale).ok_or_else(|| invalid("invalid quality"))?;
        let options = Options::default().with_serial(serial).with_quality(quality);
        let mut encoder = Encoder::new(rate, layout, &options);
        // The first call returns the header pages, even with no PCM.
        let headers = encoder.write_f32(&[]).to_vec();
        Ok(Self {
            sink,
            encoder,
            channels,
            interleaved: Vec::with_capacity(BLOCK * channels),
            headers,
        })
    }

    /// Accept any whole number of frames. Limit only at the lossy codec boundary.
    pub fn write_planar(&mut self, planes: &[&[f32]]) -> io::Result<()> {
        if planes.len() != self.channels || planes.iter().any(|p| p.len() != planes[0].len()) {
            return Err(invalid("Vorbis input does not match the channel layout"));
        }
        let frames = planes[0].len();
        for start in (0..frames).step_by(BLOCK) {
            self.interleaved.clear();
            for i in start..(start + BLOCK).min(frames) {
                for plane in planes {
                    let v = plane[i];
                    self.interleaved.push(if v.is_finite() {
                        v.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    });
                }
            }
            let pages = self.encoder.write_f32(&self.interleaved);
            if !pages.is_empty() {
                // At least one non-final audio page. Stream all pages unchanged.
                if !self.headers.is_empty() {
                    self.sink.write_all(&self.headers)?;
                    self.headers.clear();
                }
                self.sink.write_all(pages)?;
            }
        }
        Ok(())
    }

    /// Write the final granule and surface any buffered I/O error before publication.
    pub fn finish(mut self) -> io::Result<W> {
        let tail = self.encoder.finish();
        if self.headers.is_empty() {
            self.sink.write_all(&tail)?;
        } else {
            // Only the encoder's bounded final drain remains, even for long silence.
            self.headers.extend_from_slice(&tail);
            write_short_stream(&mut self.sink, &self.headers)?;
        }
        self.sink.flush()?;
        Ok(self.sink)
    }
}

// When the first audio page is also the last, FFmpeg can count the preroll
// as PCM or discard part of the tail. Put the overlap-only packet after the
// three Vorbis headers on its own page at granule zero. PacketWriter handles
// page sequences and CRCs. Do not change the encoded packets or EOS granule.
fn write_short_stream(sink: impl Write, bytes: &[u8]) -> io::Result<()> {
    let mut reader = PacketReader::new(Cursor::new(bytes));
    let mut writer = PacketWriter::new(sink);
    let mut index = 0;
    while let Some(packet) = reader
        .read_packet()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
    {
        let mut granule = packet.absgp_page();
        let end = if packet.last_in_stream() {
            PacketWriteEndInfo::EndStream
        } else if index == 3 {
            granule = 0;
            PacketWriteEndInfo::EndPage
        } else if packet.last_in_page() {
            PacketWriteEndInfo::EndPage
        } else {
            PacketWriteEndInfo::NormalPacket
        };
        let serial = packet.stream_serial();
        writer.write_packet(packet.data, serial, end, granule)?;
        index += 1;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/vorbis.rs"]
mod tests;
