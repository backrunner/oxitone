use super::*;

#[test]
fn deterministic_across_instances() {
    let mut a = Pcg32::new(42);
    let mut b = Pcg32::new(42);
    for _ in 0..64 {
        assert_eq!(a.next_u32(), b.next_u32());
    }
}

#[test]
fn floats_stay_in_unit_interval() {
    let mut rng = Pcg32::new(7);
    for _ in 0..1000 {
        let f = rng.next_f64();
        assert!((0.0..1.0).contains(&f));
    }
}

#[test]
fn hash_is_stable() {
    let parts = [
        Hash64Part::Int(99),
        Hash64Part::Int(17),
        Hash64Part::Str("auto_0003".into()),
    ];
    assert_eq!(hash64(&parts), hash64(&parts));
    assert_eq!(hash64_input(&parts), "n:99|n:17|s:auto_0003");
}
