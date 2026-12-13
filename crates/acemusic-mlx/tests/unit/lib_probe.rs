use super::*;

#[test]
#[cfg(has_mlx_native)]
fn crate_reexports_submodule_hardware_probe() {
    assert!(SUPPORTED_PLATFORM);
    let hw = probe_hardware().expect("Apple Silicon MLX hardware probe should succeed");
    assert!(hw.total_ram_gib > 4.0);
    assert!(!hw.device_name.is_empty());
}

#[test]
#[cfg(not(has_mlx_native))]
fn hardware_probe_reports_missing_native_sdk() {
    assert!(SUPPORTED_PLATFORM);
    assert!(matches!(probe_hardware(), Err(AceError::NativeUnavailable)));
}

#[test]
fn suno_stem_taxonomy_counts_are_consistent() {
    assert_eq!(stems::taxonomy::SUNO_12_ORDER.len(), 12);
    assert_eq!(stems::taxonomy::SUNO_16_ORDER.len(), 16);
    assert_eq!(stems::taxonomy::DEFAULT_BANDS.iter().sum::<usize>(), 1025);
    assert_eq!(stems::taxonomy::active_mega_instruments().len(), 29);
}
