//! Synthetic HAL memory only. Never start a device in tests.
use super::*;

fn buffer(data: &mut [u8], width: u32) -> AudioBuffer {
    AudioBuffer {
        mNumberChannels: width,
        mDataByteSize: data.len() as u32,
        mData: data.as_mut_ptr().cast(),
    }
}

fn numbers(data: &[u8]) -> Vec<f32> {
    data.chunks_exact(4)
        .map(|b| f32::from_ne_bytes(b.try_into().unwrap()))
        .collect()
}

fn state(channels: usize) -> CallbackState {
    CallbackState::new(
        Box::new(|out| {
            for (k, x) in out.iter_mut().enumerate() {
                *x = (k as f32 + 1.) / 4.;
            }
        }),
        channels,
        2,
    )
}

#[test]
fn interleaved_preserves_unaligned_bytes_and_guards() {
    let mut storage = [0xffu8; 24];
    let mut core = state(2);
    for start in 0..4 {
        storage.fill(0xff);
        let mut buf = buffer(&mut storage[start..start + 16], 2);
        // SAFETY: backing storage outlives the callback, exclusively borrowed here.
        unsafe { core.fill(std::slice::from_mut(&mut buf)) };
        assert_eq!(numbers(&storage[start..start + 16]), [0.25, 0.5, 0.75, 1.0]);
        assert!(storage[..start]
            .iter()
            .chain(&storage[start + 16..])
            .all(|&b| b == 0xff));
    }
}

#[test]
fn mixed_planar_and_interleaved_groups_preserve_channel_order_and_headroom() {
    let mut left = [0u8; 9];
    let mut right = [0u8; 16];
    let mut group = [buffer(&mut left[1..], 1), buffer(&mut right, 2)];
    // SAFETY: two disjoint output regions, both live for the call.
    unsafe { state(3).fill(&mut group) };
    assert_eq!(numbers(&left[1..]), [0.25, 1.0]);
    assert_eq!(numbers(&right), [0.5, 0.75, 1.25, 1.5]);
}

#[test]
fn mismatched_oversized_or_incomplete_buffers_are_cleared_without_pull() {
    let mut core = CallbackState::new(Box::new(|_| panic!("invalid layout consumed audio")), 2, 2);
    for size in [0, 4, 7, 12, 16] {
        let mut a = [0xffu8; 8];
        let mut b = vec![0xffu8; size];
        let mut group = [buffer(&mut a, 1), buffer(&mut b, 1)];
        // SAFETY: both buffers describe distinct live allocations.
        unsafe { core.fill(&mut group) };
        assert_eq!(a, [0; 8]);
        assert!(b.iter().all(|&v| v == 0));
    }
    let mut huge = [0xffu8; 24];
    // SAFETY: the declared size is valid even though it exceeds the prepared slice.
    unsafe { core.fill(&mut [buffer(&mut huge, 2)]) };
    assert_eq!(huge, [0; 24]);
}
