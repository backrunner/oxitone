use super::score;

fn best<'a>(query: &str, names: &[&'a str]) -> &'a str {
    names
        .iter()
        .filter_map(|n| score(query, n).map(|s| (s, *n)))
        .max_by_key(|(s, _)| *s)
        .unwrap()
        .1
}

#[test]
fn letters_must_appear_in_order() {
    assert!(score("rvb", "Reverb").is_some());
    assert!(score("bvr", "Reverb").is_none());
    assert!(score("", "Anything").is_some());
}

#[test]
fn a_later_word_start_cannot_hide_an_earlier_match() {
    assert!(score("erb", "Reverb Echo").is_some());
    assert!(score("fx", "Soft FX").is_some());
    assert!(score("声音", "原声音 声部").is_some());
}

#[test]
fn word_starts_and_runs_outrank_scattered_letters() {
    assert_eq!(best("eq", &["Frequency Shifter", "EQ", "Sequence"]), "EQ");
    assert_eq!(
        best("comp", &["Chorus output map", "Bus Compressor"]),
        "Bus Compressor"
    );
    assert_eq!(
        best("bc", &["Rebounce", "Bus Compressor"]),
        "Bus Compressor"
    );
}
