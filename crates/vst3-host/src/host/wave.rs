use crate::{Error, Result};
use hound::{SampleFormat, WavSpec, WavWriter};
use oxitone_samples::PcmWavReader;
use std::path::Path;
#[cfg(test)]
#[path = "../../tests/unit/host/wave.rs"]
mod tests;

pub struct Output {
    writer: WavWriter<std::io::BufWriter<std::fs::File>>,
    peak: f32,
    frames: u64,
}

/// Bounded offline input; no system audio device is used.
pub struct Input {
    planes: Vec<Vec<f32>>,
}
impl Input {
    pub fn open(path: &Path, sample_rate: u32) -> Result<Self> {
        // A FIFO can block before metadata is available. Check the opened
        // descriptor so a path replacement cannot bypass the size/type gate.
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NONBLOCK);
        }
        let file = options.open(path).map_err(crate::host::bundle::asset)?;
        let metadata = file.metadata().map_err(crate::host::bundle::asset)?;
        if metadata.len() > 1024 * 1024 * 1024 {
            return Err(Error::new("BudgetExceeded", "input WAV exceeds 1 GiB"));
        }
        if !metadata.is_file() {
            return Err(Error::new(
                "AssetUnavailable",
                "Input WAV must be a regular file",
            ));
        }
        let reader = PcmWavReader::new(file).map_err(|e| Error::new("AssetUnavailable", e))?;
        if !(1..=2).contains(&reader.channels()) || reader.sample_rate() != sample_rate {
            return Err(crate::invalid(
                "input WAV must be mono/stereo at the render sample rate",
            ));
        }
        let planes = reader
            .read_planar(64 * 1024 * 1024)
            .map_err(|err| Error::new(err.code, err.message))?;
        Ok(Self { planes })
    }
    pub fn fill(&self, destinations: &mut [Vec<f32>], start: u64, frames: usize) {
        let mono_output = destinations.len() == 1;
        for (channel, destination) in destinations.iter_mut().enumerate() {
            for (offset, sample) in destination.iter_mut().take(frames).enumerate() {
                let frame = start as usize + offset;
                *sample = if frame < self.planes[0].len() {
                    let left = self.planes[0][frame];
                    if self.planes.len() == 1 {
                        left
                    } else if mono_output {
                        oxitone_dsp::gain_pan::stereo_to_mono(left, self.planes[1][frame])
                    } else {
                        self.planes[channel][frame]
                    }
                } else {
                    0.0
                };
            }
        }
    }
}
impl Output {
    pub fn create(path: &Path, sample_rate: u32) -> Result<Self> {
        let spec = WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        Ok(Self {
            writer: WavWriter::new(
                std::io::BufWriter::new(
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(path)
                        .map_err(crate::host::bundle::asset)?,
                ),
                spec,
            )
            .map_err(|error| Error::new("AssetUnavailable", error))?,
            peak: 0.0,
            frames: 0,
        })
    }
    pub fn write(&mut self, left: &[f32], right: &[f32], frames: usize) -> Result<()> {
        for index in 0..frames {
            let l = left.get(index).copied().unwrap_or(0.0);
            let r = right.get(index).copied().unwrap_or(0.0);
            if !l.is_finite() || !r.is_finite() {
                return Err(Error::new("RealtimeFault", "VST3 output is not finite"));
            }
            self.peak = self.peak.max(l.abs()).max(r.abs());
            self.writer
                .write_sample(l)
                .map_err(|error| Error::new("AssetUnavailable", error))?;
            self.writer
                .write_sample(r)
                .map_err(|error| Error::new("AssetUnavailable", error))?;
        }
        self.frames += frames as u64;
        Ok(())
    }
    pub fn finish(self) -> Result<f32> {
        self.writer
            .finalize()
            .map_err(|error| Error::new("AssetUnavailable", error))?;
        Ok(self.peak)
    }
}
