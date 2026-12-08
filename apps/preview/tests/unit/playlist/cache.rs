use super::*;

#[test]
fn memo_builds_once_per_key_and_stays_bounded() {
    let memo = Memo::<usize, usize>::default();
    let mut builds = 0;
    for _ in 0..3 {
        memo.get(7, || {
            builds += 1;
            Arc::new(49)
        });
    }
    assert_eq!(builds, 1);
    for key in 0..LIMIT + 1 {
        memo.get(key, || Arc::new(key));
    }
    assert!(memo.0.lock().unwrap().len() <= LIMIT);
    assert_eq!(*memo.get(LIMIT, || unreachable!()), LIMIT);
}
