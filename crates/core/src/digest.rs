//! SHA-256 text representation shared by assets, bundles and inspection reports.

/// Encode a finalized SHA-256 digest as 64 lowercase, zero-padded hex digits.
pub fn sha256_text(digest: sha2::digest::Output<sha2::Sha256>) -> String {
    use std::fmt::Write;

    let mut text = String::with_capacity(64);
    for byte in digest {
        write!(&mut text, "{byte:02x}").expect("writing to a String cannot fail");
    }
    text
}

#[cfg(test)]
#[path = "../tests/unit/digest.rs"]
mod tests;
