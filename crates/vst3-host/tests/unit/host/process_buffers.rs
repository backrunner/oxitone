use super::*;

#[test]
fn short_blocks_change_actual_channel_lengths_without_losing_capacity() {
    let mut buffers = AudioBuffers::new(2, 2, 128, 48000.0);
    let addresses: Vec<_> = buffers
        .inputs
        .iter()
        .chain(&buffers.outputs)
        .map(|b| b.as_ptr())
        .collect();
    for frames in [1, 128, 17, 111, 7, 128] {
        set_frames(&mut buffers, frames).unwrap();
        assert_eq!(buffers.block_size, frames);
        for (buffer, address) in buffers
            .inputs
            .iter()
            .chain(&buffers.outputs)
            .zip(&addresses)
        {
            assert_eq!(buffer.len(), frames);
            assert_eq!(buffer.as_ptr(), *address);
        }
    }
    assert!(set_frames(&mut buffers, 129).is_err());
    assert!(set_frames(&mut buffers, 0).is_err());
    assert_eq!(buffers.outputs[0].len(), 128);
}
