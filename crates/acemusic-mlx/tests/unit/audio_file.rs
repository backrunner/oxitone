use super::*;

#[test]
fn generated_mix_and_planar_stems_preserve_identical_float_pcm() {
    let tmp = tempfile::tempdir().unwrap();
    let mix = tmp.path().join("mix.wav");
    let stem = tmp.path().join("stem.dat");
    let audio = [1.5, -1.375, 2f32.powi(-32), -2f32.powi(-41), 0., 0.];
    let (planar, frames) = deinterleave_stereo(&audio).unwrap();
    write_mix_wav_f32_atomic(&mix, &audio, 96_000).unwrap();
    write_stem_wav_f32_atomic(&stem, &planar, frames, 96_000).unwrap();
    let bytes = std::fs::read(mix).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize,
        bytes.len() - 8
    );
    assert_eq!(bytes, std::fs::read(&stem).unwrap());
    let (back, n, rate) = read_audio_stereo(&stem).unwrap();
    assert_eq!((back, n, rate), (planar, frames, 96_000));
}

#[test]
fn bad_pcm_cannot_replace_an_existing_take() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("prev.wav");
    std::fs::write(&path, b"old").unwrap();
    for input in [&[1f32][..], &[1., f32::NAN], &[1., f32::INFINITY], &[]] {
        assert!(write_mix_wav_f32_atomic(&path, input, 48_000).is_err());
    }
    assert!(write_stem_wav_f32_atomic(&path, &[1.; 2], 2, 48_000).is_err());
    assert!(write_mix_wav_f32_atomic(&path, &[1.; 2], 0).is_err());
    assert!(write_mix_wav_f32_atomic(&path, &[1.; 2], u32::MAX).is_err());
    assert!(deinterleave_stereo(&[0.]).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"old");
}
