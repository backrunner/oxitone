use super::phrases;

#[test]
fn resize_preserves_whole_values_and_units_in_order() {
    let detail = "Attack +4.0 dB · Sustain −6.0 dB · Focus 2000 Hz";
    assert_eq!(
        phrases(detail).collect::<Vec<_>>(),
        [detail, "Attack +4.0 dB · Sustain −6.0 dB", "Attack +4.0 dB"]
    );
    assert_eq!(phrases("0.25 beats").collect::<Vec<_>>(), ["0.25 beats"]);
    assert_eq!(phrases("").count(), 0);
}
