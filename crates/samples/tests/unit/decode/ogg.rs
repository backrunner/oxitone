use super::final_granule;

fn page(id: u32, position: u64, flags: u8, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::from(&b"OggS\0"[..]);
    out.push(flags);
    out.extend(position.to_le_bytes());
    out.extend(id.to_le_bytes());
    out.extend([0; 8]);
    out.extend([1, data.len() as u8]);
    out.extend(data);
    out
}

#[test]
fn counts_only_complete_pages_of_the_selected_serial() {
    let header = page(42, 0, 2, b"header");
    let other = page(14, 900, 4, b"unrelated");
    let last = page(42, 80, 4, &page(42, 1, 4, b"incidental capture pattern"));
    let stream = [header.clone(), last.clone(), other].concat();
    assert_eq!(final_granule(&stream, 42), Some(80));
    assert_eq!(final_granule(&stream, 14), Some(900));
    assert_eq!(final_granule(&stream, 1), None);
    for n in 0..header.len() + last.len() {
        assert_eq!(final_granule(&stream[..n], 42), None);
    }
}

#[test]
fn empty_end_page_can_follow_the_last_complete_packet() {
    let stream = [page(7, 123, 0, b"audio"), page(7, u64::MAX, 4, &[])].concat();
    assert_eq!(final_granule(&stream, 7), Some(123));
}
