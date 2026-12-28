use super::channel_count;
use coreaudio_sys::{AudioBuffer, AudioBufferList};

fn configuration(widths: &[u32]) -> Vec<u8> {
    let header = std::mem::offset_of!(AudioBufferList, mBuffers);
    let size = std::mem::size_of::<AudioBuffer>();
    let mut bytes = vec![0; header + size * widths.len()];
    bytes[..4].copy_from_slice(&(widths.len() as u32).to_ne_bytes());
    for (buffer, width) in bytes[header..].chunks_exact_mut(size).zip(widths) {
        buffer[..4].copy_from_slice(&width.to_ne_bytes());
    }
    bytes
}

#[test]
fn channel_count_never_accepts_a_prefix_of_a_route() {
    let raw = configuration(&[2, 1, 3]);
    assert_eq!(channel_count(&raw), Some(6));
    for n in 0..raw.len() {
        assert_eq!(channel_count(&raw[..n]), None, "accepted {n} bytes");
    }
    assert_eq!(channel_count(&configuration(&[u32::MAX, 2])), None);
    assert_eq!(channel_count(&configuration(&[])), Some(0));
}
