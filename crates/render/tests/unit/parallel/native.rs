use super::*;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Barrier;

#[test]
fn changing_batch_width_visits_every_index_exactly_once() {
    let pool = RtPool::new(3);
    let values: [AtomicUsize; 29] = std::array::from_fn(|_| AtomicUsize::new(0));
    for epoch in 1..=5000 {
        let count = [29, 2, 8, 3, 1, 0, 13, 4][epoch % 8];
        pool.for_each(count, &|index| {
            assert!(index < count);
            assert_eq!(values[index].swap(epoch, Ordering::Relaxed), 0);
            Ok(())
        })
        .unwrap();
        for (index, value) in values.iter().enumerate() {
            assert_eq!(
                value.swap(0, Ordering::Relaxed),
                if index < count { epoch } else { 0 }
            );
        }
    }
}

#[test]
fn nested_dispatch_falls_back_to_the_caller() {
    let pool = RtPool::new(1);
    let visits = AtomicUsize::new(0);
    pool.for_each(8, &|_| {
        let current = thread::current().id();
        pool.for_each(4, &|_| {
            assert_eq!(thread::current().id(), current);
            visits.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })
    })
    .unwrap();
    assert_eq!(visits.load(Ordering::Relaxed), 32);
}

#[test]
fn caller_and_helper_failures_release_borrows_and_leave_workers_reusable() {
    let pool = RtPool::new(1);
    let owner = thread::current().id();
    for fail_on_owner in [false, true] {
        for panics in [false, true] {
            let meet = Barrier::new(2);
            let before_exit = AtomicBool::new(false);
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                pool.for_each(2, &|_| {
                    // Force exactly one item on each thread.
                    meet.wait();
                    if (thread::current().id() == owner) == fail_on_owner {
                        if panics {
                            panic!("test unwind");
                        }
                        return Err(OxitoneError::new("TestError", "failed"));
                    }
                    thread::sleep(std::time::Duration::from_millis(2));
                    before_exit.store(true, Ordering::Relaxed);
                    Ok(())
                })
            }));
            if panics {
                assert!(outcome.is_err());
            } else {
                assert_eq!(outcome.unwrap().unwrap_err().code, "TestError");
            }
            assert!(before_exit.load(Ordering::Relaxed));
            assert!(pool.inner.task_data.load(Ordering::Relaxed).is_null());
            assert!(pool.inner.failures.is_empty());
            assert!(!pool.inner.in_use.0.load(Ordering::Relaxed));
            let hits = AtomicUsize::new(0);
            pool.for_each(11, &|_| {
                hits.fetch_add(1, Ordering::Relaxed);
                Ok(())
            })
            .unwrap();
            assert_eq!(hits.load(Ordering::Relaxed), 11);
        }
    }
}
