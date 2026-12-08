use super::*;
#[test]
fn interrupted_encoding_never_publishes_partial_asset() {
    let directory =
        std::env::temp_dir().join(format!("oxitone-cache-failure-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let error = publish(&directory, |writer| {
        writer.write_all(b"partial")?;
        Err(io::Error::other("injected write failure"))
    })
    .unwrap_err();
    assert_eq!(error.code, codes::ASSET_UNAVAILABLE);
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
    fs::remove_dir(&directory).unwrap();
}
