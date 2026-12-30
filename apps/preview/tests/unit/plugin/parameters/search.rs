use super::{matches, words};

#[test]
fn find_by_label_and_id_in_either_order() {
    let yes = |q| matches(&words(q), "Cutoff frequency", "filter2.cutoff");
    assert!(yes("FREQUENCY  Filter2"));
    assert!(yes("filter2.cutoff"));
    assert!(yes("   "));
    assert!(!yes("filter1 cutoff"));
    assert!(!yes("resonance"));
    let terms = words("参数 4095");
    assert!(matches(&terms, "高通参数", "4095"));
    assert!(!matches(&terms, "高通参数", "409"));
}
