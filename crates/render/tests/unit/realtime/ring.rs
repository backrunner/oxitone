use super::*;

#[test]
fn ring_roundtrip_preserves_order() {
    let ring = SpscRing::new(8, 2);
    let input: Vec<f32> = (0..16).map(|i| i as f32).collect();
    assert_eq!(ring.write_frames(&input), 8);
    assert_eq!(ring.available_to_read_frames(), 8);
    assert_eq!(ring.write_frames(&input), 0, "full ring refuses writes");
    let mut out = vec![0.0; 10];
    assert_eq!(ring.read_frames(&mut out), 5);
    assert_eq!(out, input[..10]);
    assert_eq!(ring.available_to_read_frames(), 3);
}

#[test]
fn ring_wraps_around() {
    let ring = SpscRing::new(4, 2);
    let a = [1.0, 2.0, 3.0, 4.0];
    let b = [5.0, 6.0];
    assert_eq!(ring.write_frames(&a), 2);
    let mut out = vec![0.0; 2];
    assert_eq!(ring.read_frames(&mut out), 1);
    assert_eq!(ring.write_frames(&a), 2);
    assert_eq!(ring.write_frames(&b), 1);
    let mut all = vec![0.0; 10];
    assert_eq!(ring.read_frames(&mut all), 4);
    assert_eq!(all, [3.0, 4.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0, 0.0]);
}

#[test]
fn ring_survives_concurrent_stress() {
    // Producer/consumer threads exchange a monotonically increasing
    // sequence; any race shows up as a discontinuity.
    let ring = std::sync::Arc::new(SpscRing::new(256, 2));
    let producer_ring = ring.clone();
    let consumer_ring = ring;
    let total_frames = 2_000_000usize;
    let producer = std::thread::spawn(move || {
        let mut value = 0.0f32;
        let mut buffer = vec![0.0; 128 * 2];
        let mut sent = 0;
        while sent < total_frames {
            for slot in &mut buffer {
                *slot = value;
                value += 1.0;
            }
            let frames = buffer.len() / 2;
            let written = producer_ring.write_frames(&buffer);
            sent += written;
            // Rewind unwritten samples (they must be resent).
            if written < frames {
                value -= ((frames - written) * 2) as f32;
            }
        }
    });
    let consumer = std::thread::spawn(move || {
        let mut expected = 0.0f32;
        let mut got = 0;
        let mut buffer = vec![0.0; 96 * 2];
        while got < total_frames {
            let read = consumer_ring.read_frames(&mut buffer);
            for &sample in &buffer[..read * 2] {
                assert_eq!(sample, expected, "sequence broke");
                expected += 1.0;
            }
            got += read;
            if read == 0 {
                std::thread::yield_now();
            }
        }
    });
    producer.join().unwrap();
    consumer.join().unwrap();
}

#[test]
fn ring_preserves_exact_non_power_of_two_capacity() {
    let ring = SpscRing::new(3, 2);
    assert_eq!(ring.capacity_frames(), 3);
    let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    assert_eq!(ring.write_frames(&input), 3);
    assert_eq!(ring.available_to_read_frames(), 3);
    assert_eq!(ring.available_to_write_frames(), 0);
    let mut out = [0.0; 4];
    assert_eq!(ring.read_frames(&mut out), 2);
    assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(ring.write_frames(&input[4..]), 2);
    let mut rest = [0.0; 6];
    assert_eq!(ring.read_frames(&mut rest), 3);
    assert_eq!(rest, [5.0, 6.0, 5.0, 6.0, 7.0, 8.0]);
}

#[test]
fn queue_push_pop_and_full() {
    let queue = SpscQueue::new(2);
    assert!(queue.push(1).is_ok());
    assert!(queue.push(2).is_ok());
    assert_eq!(queue.push(3), Err(3));
    assert_eq!(queue.pop(), Some(1));
    assert_eq!(queue.pop(), Some(2));
    assert_eq!(queue.pop(), None);
}
