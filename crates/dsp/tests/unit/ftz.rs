use super::*;

#[test]
fn guard_enables_ftz_daz() {
    let _guard = FtzGuard::new();
    assert!(ftz_daz_enabled());
}

#[test]
fn flush_kills_subnormals_and_non_finites() {
    assert_eq!(flush_denormal(1e-42), 0.0);
    assert_eq!(flush_denormal(-1e-42), 0.0);
    assert_eq!(flush_denormal(f32::NAN), 0.0);
    assert_eq!(flush_denormal(f32::INFINITY), 0.0);
    assert_eq!(flush_denormal(f32::NEG_INFINITY), 0.0);
    assert_eq!(flush_denormal(1e-37), 1e-37);
    assert_eq!(flush_denormal(0.0), 0.0);
    assert_eq!(flush_denormal_f64(1e-320), 0.0);
    assert_eq!(flush_denormal_f64(f64::NAN), 0.0);
    assert_eq!(flush_denormal_f64(f64::INFINITY), 0.0);
    assert_eq!(flush_denormal_f64(1e-300), 1e-300);
}
