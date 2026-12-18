use super::*;

#[test]
fn capture_requires_a_new_complete_and_decodable_window() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("review.png");
    fs::write(&target, b"previous review").unwrap();
    let mut data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut data, 2, 1);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 255]).unwrap();
        writer.finish().unwrap();
    }
    let image = WindowImage::new(&target).unwrap();
    assert!(!image.written());
    fs::write(&image.path, &data[..data.len() - 5]).unwrap();
    assert!(!image.written());
    assert!(image.publish().is_err());

    let image = WindowImage::new(&target).unwrap();
    let mut corrupt = data.clone();
    corrupt[0] = 0;
    fs::write(&image.path, &corrupt).unwrap();
    assert!(image.written());
    assert!(image.publish().is_err());
    assert_eq!(fs::read(&target).unwrap(), b"previous review");

    let image = WindowImage::new(&target).unwrap();
    fs::write(&image.path, &data).unwrap();
    image.publish().unwrap();
    assert_eq!(fs::read(&target).unwrap(), data);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
