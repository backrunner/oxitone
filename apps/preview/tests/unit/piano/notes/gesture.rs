use super::set_patch;
use crate::document::wire::SourceNote;
use serde_json::json;

fn tagged() -> SourceNote {
    SourceNote {
        pitch: 60,
        start: 1.,
        duration: 0.5,
        velocity: 0.8,
        off_velocity: Some(0.3),
        chance: Some(0.5),
        voice: Some(1),
        tags: Some(vec!["accent".into()]),
    }
}

#[test]
fn copies_keep_attributes_and_sets_omit_unchanged_ones() {
    let before = tagged();
    assert_eq!(
        json!({ "insert": before }),
        json!({ "insert": {
            "pitch": 60, "start": 1.0, "duration": 0.5, "velocity": 0.8,
            "offVelocity": 0.3, "chance": 0.5, "voice": 1, "tags": ["accent"]
        }})
    );
    let moved = SourceNote {
        start: 2.,
        ..before.clone()
    };
    assert_eq!(
        set_patch(&before, &moved),
        json!({ "pitch": 60, "start": 2.0, "duration": 0.5, "velocity": 0.8 })
    );
    let retagged = SourceNote {
        tags: None,
        ..before.clone()
    };
    assert_eq!(
        set_patch(&before, &retagged)["tags"],
        serde_json::Value::Null
    );
}

#[test]
fn plain_notes_serialize_without_optional_fields() {
    let note = SourceNote {
        pitch: 64,
        start: 0.,
        duration: 1.,
        velocity: 0.7,
        ..Default::default()
    };
    assert_eq!(
        json!(note),
        json!({ "pitch": 64, "start": 0.0, "duration": 1.0, "velocity": 0.7 })
    );
    let parsed: SourceNote = serde_json::from_value(json!({
        "pitch": 64, "start": 0, "duration": 1, "velocity": 0.7, "voice": 2
    }))
    .unwrap();
    assert_eq!(parsed.voice, Some(2));
}
