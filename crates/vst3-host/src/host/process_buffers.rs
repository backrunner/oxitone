//! Match the loader's processing length to the requested frames, reusing allocated capacity.
use vst3_host::audio::AudioBuffers;

pub(crate) fn set_frames(buffers: &mut AudioBuffers, frames: usize) -> crate::Result<()> {
    if frames == 0
        || buffers
            .inputs
            .iter()
            .chain(&buffers.outputs)
            .any(|b| frames > b.capacity())
    {
        return Err(crate::invalid(
            "VST3 block exceeds prepared buffer capacity",
        ));
    }
    for channel in buffers.inputs.iter_mut().chain(&mut buffers.outputs) {
        channel.resize(frames, 0.0);
    }
    buffers.block_size = frames;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/host/process_buffers.rs"]
mod tests;
