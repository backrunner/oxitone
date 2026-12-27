//! Prepared stereo bus routing buffers and delays. No allocation during staging/capture.
pub(in crate::bus) mod build;
pub(in crate::bus) mod process;

use super::{StereoSum, SumDelay};
use crate::DelayLine;
use oxitone_core::OxitoneError;
use oxitone_graph::PluginInstance;

pub(in crate::bus) fn delay(frames: usize, block: usize) -> DelayLine {
    let mut line = DelayLine::new(frames, block);
    line.set_delay(frames);
    line
}

pub(in crate::bus) struct InputRoute {
    pub bus_index: usize,
    pub incoming: StereoSum,
    pub delay: SumDelay,
}
impl InputRoute {
    pub fn new(bus_index: usize, prefix: usize, block: usize) -> Self {
        Self {
            bus_index,
            incoming: StereoSum::new(block),
            delay: SumDelay::new(prefix),
        }
    }
    pub fn stage(
        &mut self,
        plugin: &mut dyn PluginInstance,
        frames: usize,
    ) -> Result<(), OxitoneError> {
        let [left, right] = plugin.input_bus_mut(self.bus_index).ok_or_else(|| {
            OxitoneError::new("RealtimeFault", "insert auxiliary input is unavailable")
        })?;
        if left.len() < frames || right.len() < frames {
            return Err(OxitoneError::new(
                "RealtimeFault",
                "insert auxiliary input is too short",
            ));
        }
        self.delay.stage(&self.incoming, left, right, frames);
        Ok(())
    }
}

pub(in crate::bus) struct SidechainInput {
    pub aligned: [Vec<f32>; 2],
    pub delay: SumDelay,
}
impl SidechainInput {
    pub fn new(prefix: usize, block: usize) -> Self {
        Self {
            aligned: [vec![0.; block], vec![0.; block]],
            delay: SumDelay::new(prefix),
        }
    }
    pub fn stage(&mut self, sum: &StereoSum, frames: usize) {
        let [left, right] = &mut self.aligned;
        self.delay.stage(sum, left, right, frames);
    }
}

pub(in crate::bus) struct OutputRoute {
    pub bus_index: usize,
    pub dest_index: usize,
    pub wet: [Vec<f32>; 2],
    pub aligned: [Vec<f32>; 2],
    pub catchup: DelayLine,
    pub route_delay: DelayLine,
}
impl OutputRoute {
    pub fn new(bus_index: usize, dest_index: usize, block: usize) -> Self {
        Self {
            bus_index,
            dest_index,
            wet: [vec![0.; block], vec![0.; block]],
            aligned: [vec![0.; block], vec![0.; block]],
            catchup: delay(0, block),
            route_delay: delay(0, block),
        }
    }
    pub fn capture(
        &mut self,
        plugin: &dyn PluginInstance,
        frames: usize,
    ) -> Result<(), OxitoneError> {
        let output = plugin.output_bus(self.bus_index).ok_or_else(|| {
            OxitoneError::new("RealtimeFault", "insert auxiliary output is unavailable")
        })?;
        for (dst, src) in self.wet.iter_mut().zip(output) {
            if src.len() < frames {
                return Err(OxitoneError::new(
                    "RealtimeFault",
                    "insert auxiliary output is too short",
                ));
            }
            dst[..frames].copy_from_slice(&src[..frames]);
        }
        Ok(())
    }
    pub fn align(&mut self, frames: usize) {
        let [out_l, out_r] = &mut self.aligned;
        if self.catchup.delay_frames() == 0 {
            out_l[..frames].copy_from_slice(&self.wet[0][..frames]);
            out_r[..frames].copy_from_slice(&self.wet[1][..frames]);
            return;
        }
        out_l[..frames].fill(0.);
        out_r[..frames].fill(0.);
        self.catchup.process_add(
            &self.wet[0][..frames],
            &self.wet[1][..frames],
            1.,
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
    }
}

pub(in crate::bus) struct InputSend {
    pub dest_index: usize,
    pub insert_index: usize,
    pub input_index: usize,
    pub delay: DelayLine,
}
