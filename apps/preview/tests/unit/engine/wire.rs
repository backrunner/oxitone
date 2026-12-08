use super::*;
#[test]
fn fragmented_frames_versions_and_limits() {
    let value = json!({"protocolVersion":"1.0","type":"query"});
    let mut bytes = vec![];
    write_frame(&mut bytes, &value).unwrap();
    assert!(matches!(
        decode(read_frame(&mut &bytes[..]).unwrap().unwrap()).unwrap(),
        Frame::Query
    ));
    assert!(decode(json!({"protocolVersion":"2.0","type":"query"})).is_err());
    assert!(decode(json!({"protocolVersion":"1.0","type":"setParameter"})).is_err());
    assert!(read_frame(&mut &bytes[..bytes.len() - 1]).is_err());
    assert!(read_frame(&mut &(MAX_FRAME as u32 + 1).to_be_bytes()[..]).is_err());
}
