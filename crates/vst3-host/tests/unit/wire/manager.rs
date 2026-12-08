use super::*;
#[test]
fn requires_a_supported_version_bounded_capacity_and_format() {
    let valid = ManagerOptions {
        manager_version: 1,
        sample_rate: 48000,
        block_size: 128,
        capacity: 2,
    };
    valid.validate().unwrap();
    for config in [
        ManagerOptions {
            sample_rate: 0,
            ..valid
        },
        ManagerOptions {
            sample_rate: 192001,
            ..valid
        },
        ManagerOptions {
            block_size: 0,
            ..valid
        },
        ManagerOptions {
            block_size: 4097,
            ..valid
        },
        ManagerOptions {
            capacity: 1,
            ..valid
        },
        ManagerOptions {
            capacity: 17,
            ..valid
        },
    ] {
        assert_eq!(config.validate().unwrap_err().code, "PluginConfigInvalid");
    }
    assert_eq!(
        ManagerOptions {
            manager_version: 2,
            ..valid
        }
        .validate()
        .unwrap_err()
        .code,
        "ProtocolVersionUnsupported"
    );
    let mut value = serde_json::to_value(valid).unwrap();
    value["autoRestart"] = true.into();
    assert!(serde_json::from_value::<ManagerOptions>(value).is_err());
}
