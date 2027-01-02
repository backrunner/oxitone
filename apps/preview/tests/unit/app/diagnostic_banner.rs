use super::fits_row;
use crate::engine::model::Diagnostic;

fn error(message: &str, path: Option<&str>) -> Diagnostic {
    Diagnostic {
        code: "DraftInvalid".into(),
        message: message.into(),
        path: path.map(Into::into),
    }
}

#[test]
fn only_details_that_do_not_fit_the_row_can_be_expanded() {
    let short = "song.ts:3:27 · Expression expected.";
    assert!(fits_row(&error(short, None), 1060.));
    assert!(fits_row(&error(&format!("{short}\n"), None), 1060.));
    assert!(!fits_row(&error(short, Some("$.tracks[0]")), 1060.));
    assert!(!fits_row(&error("first\nsecond", None), 1440.));
    let long = "x".repeat(120);
    assert!(!fits_row(&error(&long, None), 1060.));
    assert!(fits_row(&error(&long, None), 1440.));
    assert!(!fits_row(&error(&"音".repeat(100), None), 1440.));
}
