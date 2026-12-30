//! One ink and one stroke weight, on a 32 × 24 grid. The GPUI atlas stores
//! each silhouette at the requested size. A theme change only changes the ink.
use gpui::{prelude::*, *};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    key: &'static str,
    data: &'static [u8],
}

pub(crate) fn mark(shape: Mark, ink: u32, width: f32) -> Div {
    div()
        .w(px(width))
        .h(px(width * 0.75))
        .flex_shrink_0()
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, w, cx| {
                    let _ = w.paint_svg(
                        at,
                        shape.key.into(),
                        Some(shape.data),
                        TransformationMatrix::unit(),
                        rgb(ink).into(),
                        cx,
                    );
                },
            )
            .size_full(),
        )
}

// Build the small embedded documents at compile time. No file I/O or string
// formatting on the paint path, and no second list of keys for the atlas.
macro_rules! marks {
    ($($id:literal => $path:literal,)+) => {
        pub(super) fn for_device(id: &str) -> Option<Mark> {
            match id {
                $($id => Some(Mark {
                    key: concat!("oxitone-device-", $id),
                    data: concat!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="24" viewBox="0 0 32 24">"#,
                        r#"<path stroke="black" stroke-width="3.5" stroke-linejoin="round" fill="none" d=""#,
                        $path, r#""/></svg>"#
                    ).as_bytes(),
                }),)+
                _ => None,
            }
        }
    }
}

marks! {
    "wavetable" => "M2 6.5Q9 0.5 16 6.5T30 6.5M2 12Q9 6 16 12T30 12M2 17.5Q9 11.5 16 17.5T30 17.5",
    "additive" => "M3 1V23M9.5 5V19M16 3V21M22.5 8V16M29 6V18",
    "noise" => "M3 8V16M8.2 3V21M13.4 9V15M18.6 1V23M23.8 7V17M29 5V19",
    "drumkit" => "M2 5H10M12 5H20M22 5H30M2 12H10M12 12H20M22 12H30M2 19H10M12 19H20M22 19H30",
    "sampler" => "M3 9V15M8.2 4V20M13.4 1V23M18.6 5V19M23.8 7V17M29 10V14",
    "multisampler" => "M2 6H7L11 2L16 10L21 6H30M2 14H7L11 10L16 18L21 14H30M2 21H9M22 21H30",
    "slicer" => "M2 18L9 6V18M12 18L19 6V18M22 18L29 6V18",

    "eq" => "M1 15H6C11 15 10 4 16 4S21 15 26 15H31M1 21H31",
    "dynamic-eq" => "M1 12H7C11 12 12 3 16 3S21 12 25 12H31M7 12C11 12 12 21 16 21S21 12 25 12",
    "filter" => "M1 4H13Q16 4 18 7L29 22M1 11H9Q12 11 14 14L20 22M1 18H8",
    "nonlinear-filter" => "M1 10H7C11 10 11 3 15 3S21 20 31 20M1 17H9L14 13L19 21",
    "isolator" => "M5 2V22M1 15H9M16 2V22M12 7H20M27 2V22M23 13H31",
    "bass-contour" => "M1 16H5C9 16 8 4 13 4S16 20 21 20S23 10 28 10H31",
    "spectral-balancer" => "M3 8V22M9.5 12V22M16 9V22M22.5 6V22M29 10V22M1 2H31",

    "compressor" => "M2 21L16 7L30 2M12 21L21 12L30 9M22 21L30 17",
    "bus-compressor" => "M2 14L12 4H30M2 21H5L15 11H30M12 21H15L18 18H30",
    "gate" => "M1 20H12V4H30M20 8V20H31M2 4H7",
    "limiter" => "M2 22L18 6H31M1 6H12M13 22L22 13H31",
    "maximizer" => "M1 3H31M3 22L16 9L29 22M12 22L16 18L20 22",
    "compactor" => "M1 4H8L16 12L24 4H31M1 20H8L16 12L24 20H31",
    "multiband" => "M2 4H10M2 11H10M2 18H10M12 7H20M12 14H20M12 21H20M22 3H30M22 10H30M22 17H30",
    "multiband-dynamics" => "M2 10L8 4H12M11 15L17 9H21M20 21L26 15H30M2 21L8 15H12M20 10L26 4H30",
    "multiband-transient" => "M2 21L5 3L10 21M12 21L15 9L20 21M22 21L25 5L30 21",
    "de-esser" => "M1 5H9C14 5 11 21 16 21S18 5 23 5H31M1 12H8M24 12H31",
    "transient-shaper" => "M1 19H5L9 3Q13 19 31 19M16 4Q21 12 31 12",

    "distortion" => "M2 17L9 3L13 13L19 5L23 17L30 6M6 22H14M18 22H26",
    "clipper" => "M2 12L7 5H12L20 19H25L30 12M2 19H12M20 5H30",
    "saturator" => "M1 15H6C14 15 12 4 20 4H31M1 21H9C20 21 17 10 26 10H31",
    "bitcrush" => "M1 20H8V14H15V8H22V3H31M16 21H23V15H31",
    "exciter" => "M1 14H8L12 5L17 20L22 5L26 14H31M1 21H9M24 21H31",
    "warmth" => "M7 22C-2 13 14 10 9 2M17 22C8 13 24 10 19 2M27 22C18 13 34 10 29 2",
    "bass-enhancer" => "M2 16Q16 -9 30 16M7 20Q16 5 25 20M13 21Q16 17 19 21",
    "tape" => "M15 9A6.5 6.5 0 1 1 2 9A6.5 6.5 0 1 1 15 9M30 9A6.5 6.5 0 1 1 17 9A6.5 6.5 0 1 1 30 9M7 9H10M22 9H25M2 21H30M8.5 15V21M23.5 15V21",

    "delay" => "M3 1V23M9.5 3V21M16 5V19M22.5 7V17M29 9V15",
    "reverb" => "M1 8L16 3L31 8M1 15L16 10L31 15M1 22L16 17L31 22",
    "convolver" => "M3 2V22M9.5 6V18M16 10V14M22.5 4V20M29 8V16",
    "resonator" => "M1 20C6 20 5 4 9 4S12 20 16 20S19 4 23 4S26 20 31 20",
    "chorus" => "M1 12H7C15 12 16 4 24 4H31M7 12C15 12 16 20 24 20H31M17 12H31",
    "flanger" => "M1 4C11 4 13 20 23 20H31M1 20C11 20 13 4 23 4H31M1 12H6M26 12H31",
    "phaser" => "M2 7C6 7 7 20 11 20S17 4 21 4S26 17 30 17M2 17C6 17 7 4 11 4S17 20 21 20S26 7 30 7",
    "pitch-shifter" => "M3 13L16 3L29 13M3 22L16 12L29 22",
    "frequency-shifter" => "M3 3L12 12L3 21M13 3L22 12L13 21M29 2V22",
    "auto-pan" => "M2 12H30M10 4L2 12L10 20M22 4L30 12L22 20M16 1V6M16 18V23",

    "balance" => "M11 3L2 12L11 21M21 3L30 12L21 21M16 2V22",
    "spreader" => "M12 3L2 12L12 21M20 3L30 12L20 21M13 12H19",
    "stereo-imager" => "M21 12A9.5 9.5 0 1 1 2 12A9.5 9.5 0 1 1 21 12M30 12A9.5 9.5 0 1 1 11 12A9.5 9.5 0 1 1 30 12",
    "utility" => "M1 7H31M1 17H31M10 1V13M22 11V23",

    "spectrum" => "M3 15V22M8.2 8V22M13.4 2V22M18.6 5V22M23.8 11V22M29 16V22",
    "oscilloscope" => "M1 12H6L10 3L16 21L22 4L26 12H31",
    "vectorscope" => "M3 12L16 2.5L29 12L16 21.5ZM12 12L16 9L20 12L16 15Z",
    "spectrogram" => "M1 4H14M18 4H29M5 10H21M25 10H31M1 16H8M12 16H27M6 22H19M23 22H31",
    "loudness" => "M1 5H21M1 12H29M1 19H17M26 5H30M22 19H26",
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/skin/mark.rs"]
mod tests;
