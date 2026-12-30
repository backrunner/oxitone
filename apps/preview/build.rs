//! Ship the welcome illustration at the panel's 2x resolution. Compiling it once
//! keeps SVG layout and the large intermediate canvas off the startup path.
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() {
    const ART: &str = "src/desktop/glass-harbor.svg";
    println!("cargo:rerun-if-changed={ART}");
    let bytes = fs::read(ART).expect("Glass Harbor cover");
    let scene = usvg::Tree::from_data(&bytes, &usvg::Options::default()).expect("valid vector art");
    let mut pixels = tiny_skia::Pixmap::new(924, 616).unwrap();
    let scale = 924. / scene.size().width();
    resvg::render(
        &scene,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("glass-harbor.png");
    pixels.save_png(output).expect("rasterized project cover");
}
