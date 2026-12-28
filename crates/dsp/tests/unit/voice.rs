use super::*;

#[test]
fn allocates_free_slots_first() {
    let mut pool = VoicePool::<f32, 4>::new();
    let a = pool.allocate(0.5);
    let b = pool.allocate(0.5);
    assert_ne!(a, b);
    assert_eq!(pool.active_count(), 2);
    pool.release(a);
    assert_eq!(pool.allocate(0.5), a);
}

#[test]
fn steals_quietest_then_oldest() {
    let mut pool = VoicePool::<f32, 4>::new();
    for level in [0.5, 0.1, 0.9, 0.1] {
        pool.allocate(level);
    }
    // Slots 1 and 3 tie at 0.1; slot 1 is older.
    assert_eq!(pool.allocate(1.0), 1);
    // Slot 3 is now the quietest.
    assert_eq!(pool.allocate(1.0), 3);
    pool.update_level(0, 0.01);
    assert_eq!(pool.allocate(1.0), 0);
}

#[test]
fn iter_active_yields_slot_order() {
    let mut pool = VoicePool::<f32, 8>::new();
    pool.allocate(1.0);
    pool.allocate(1.0);
    pool.allocate(1.0);
    pool.release(1);
    let active: Vec<usize> = pool.iter_active().collect();
    assert_eq!(active, vec![0, 2]);
}

#[test]
fn pool_size_is_independent_of_polyphony_and_reset_reuses_storage() {
    type Pool = VoicePool<[u64; 32], 1024>;
    assert_eq!(
        std::mem::size_of::<Pool>(),
        std::mem::size_of::<VoicePool<u8, 1>>()
    );
    let mut pool = Pool::new();
    let first = pool.slot(0) as *const _;
    for i in 0..pool.capacity() {
        assert_eq!(pool.allocate(0.0), i);
    }
    pool.clear();
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.allocate(0.5), 0);
    assert_eq!(pool.slot(0) as *const _, first);
}

#[test]
fn clear_with_resets_released_and_stolen_voices_once_and_skips_pristine_slots() {
    let mut pool = VoicePool::<usize, 4>::new();
    let first = pool.allocate(1.);
    let second = pool.allocate(0.5);
    pool.slot_mut(first).voice = 3;
    pool.slot_mut(second).voice = 7;
    pool.release(first);
    let mut calls = 0;
    pool.clear_with(|state| {
        assert_ne!(*state, 0);
        *state = 0;
        calls += 1;
    });
    assert_eq!(calls, 2);
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.slot(first).level(), 0.);
    assert_eq!(pool.slot(second).voice, 0);
    pool.clear_with(|_| panic!("clean voice was reset again"));
    for i in 0..pool.capacity() {
        assert_eq!(pool.allocate(1.), i);
        pool.slot_mut(i).voice = i + 1;
    }
    assert_eq!(pool.allocate(0.5), 0);
    let mut history = [0usize; 4];
    let mut i = 0;
    pool.clear_with(|v| {
        history[i] = *v;
        i += 1;
    });
    assert_eq!(history, [1, 2, 3, 4]);
    assert_eq!(pool.allocate(0.5), 0);
}
