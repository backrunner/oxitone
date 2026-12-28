use super::*;
use std::sync::atomic::AtomicUsize;
use std::thread;

#[test]
fn a_late_helper_never_holds_up_or_borrows_a_finished_batch() {
    let batch = Batch::default();
    for count in [7, 1, 4, 0, 7, 3] {
        let published = batch.publish(count);
        for id in 0..7 {
            assert_eq!(batch.invited(1 << id), id < count);
        }
        // None of these helpers has run yet. Closing must not wait for
        // them, even if this publication has the same width as a prior one.
        drop(published);
        for id in 0..7 {
            assert!(batch.try_join(1 << id).is_none());
        }
    }
}

#[test]
fn closing_retracts_unclaimed_work_but_observes_every_participant_write() {
    let batch = Batch::default();
    let values = [AtomicUsize::new(0), AtomicUsize::new(0)];
    thread::scope(|scope| {
        let published = batch.publish(3);
        for (i, value) in values.iter().enumerate() {
            let active = batch.try_join(1 << i).unwrap();
            assert!(batch.try_join(1 << i).is_none());
            let batch = &batch;
            scope.spawn(move || {
                // Simulate finishing a task only once the owner has closed
                // the gate to the third helper.
                while batch.invited(4) {
                    thread::yield_now();
                }
                assert!(batch.try_join(4).is_none());
                value.store(i + 1, Ordering::Relaxed);
                drop(active);
            });
        }
        drop(published);
        // These loads precede the scoped thread joins.
        assert_eq!(values[0].load(Ordering::Relaxed), 1);
        assert_eq!(values[1].load(Ordering::Relaxed), 2);
    });
}
