use super::sha256_text;
use sha2::{Digest, Sha256};

#[test]
fn sha256_text_preserves_zero_padding_and_lowercase() {
    assert_eq!(
        sha256_text(Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
