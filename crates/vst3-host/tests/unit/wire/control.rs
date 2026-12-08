use super::*;
use serde_json::json;
#[test]
fn rejects_versions_unknown_fields_and_invalid_parameters() {
    for command in [
        json!({"kind":"setParameter","parameterId":-1,"value":0.5}),
        json!({"kind":"poll","pcm":[]}),
        json!({"kind":"restore"}),
    ] {
        assert!(serde_json::from_value::<Command>(command).is_err());
    }
    for value in [-1., 1.1, f64::NAN] {
        assert!(Command::SetParameter {
            parameter_id: 0,
            value
        }
        .validate()
        .is_err());
    }
    assert_eq!(
        Request {
            control_protocol_version: 2,
            command: Command::Poll {}
        }
        .validate()
        .unwrap_err()
        .code,
        "ProtocolVersionUnsupported"
    );
}
