use super::byte_offset;

#[test]
fn maps_typescript_diagnostics_to_utf8_carets() {
    let text = "// 🎼\r\n鼓🎵;\u{2028}x\ry\n";
    assert_eq!(byte_offset(text, 1, 1), Some(0));
    assert_eq!(byte_offset(text, 2, 1), text.find('鼓'));
    assert_eq!(byte_offset(text, 2, 4), text.find(';'));
    assert_eq!(byte_offset(text, 3, 1), text.find('x'));
    assert_eq!(byte_offset(text, 4, 1), text.find('y'));
    assert_eq!(byte_offset(text, 5, 1), Some(text.len()));
}

#[test]
fn rejects_invalid_positions_including_half_an_emoji() {
    let text = "🎵\n";
    for (line, column) in [(0, 1), (1, 0), (1, 2), (1, 4), (3, 1)] {
        assert_eq!(byte_offset(text, line, column), None);
    }
    assert_eq!(byte_offset(text, 1, 3), text.find('\n'));
}
