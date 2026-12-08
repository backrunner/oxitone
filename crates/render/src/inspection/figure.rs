//! Fixed-reference PNGs. All panels share the same absolute sample-frame mapping.
mod score_panel;
use super::{
    io_error,
    measure::Measurement,
    score::Score,
    spectrum::{self, BANDS, FLOOR},
    timeline::Timeline,
};
use oxitone_core::OxitoneError;
use plotters::{coord::Shift, prelude::*};
use std::{fs::File, io::BufWriter, path::Path};

const WIDTH: u32 = 1200;
const LEFT: i32 = 243;
const RIGHT: i32 = 1150;
const TOP: i32 = 110;
const BOTTOM: i32 = 342;
type Canvas<'a> = DrawingArea<BitMapBackend<'a>, Shift>;

fn text(
    area: &Canvas<'_>,
    x: i32,
    y: i32,
    content: impl Into<String>,
    size: u32,
) -> Result<(), OxitoneError> {
    let content = content.into();
    let cjk = content
        .chars()
        .any(|c| matches!(c as u32,0x2e80..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff));
    let family = if cjk {
        if cfg!(target_os = "macos") {
            "Hiragino Sans GB"
        } else if cfg!(target_os = "windows") {
            "Microsoft YaHei"
        } else {
            "Noto Sans CJK SC"
        }
    } else {
        "sans-serif"
    };
    area.draw(&Text::new(
        content,
        (x, y),
        (family, size).into_font().color(&RGBColor(27, 52, 60)),
    ))
    .map_err(io_error)
}
fn fill(
    area: &Canvas<'_>,
    x: i32,
    y: i32,
    r: i32,
    b: i32,
    color: RGBColor,
) -> Result<(), OxitoneError> {
    area.draw(&Rectangle::new([(x, y), (r + 1, b + 1)], color.filled()))
        .map_err(io_error)
}
fn scale(value: f32) -> RGBColor {
    const STOPS: [[u8; 3]; 5] = [
        [19, 19, 38],
        [66, 38, 98],
        [154, 60, 109],
        [235, 119, 75],
        [255, 234, 155],
    ];
    let scaled = value.clamp(0., 1.) * 4.;
    let i = (scaled.floor() as usize).min(3);
    let rgb: [u8; 3] = std::array::from_fn(|c| {
        let a = STOPS[i][c] as f32;
        (a + (STOPS[i + 1][c] as f32 - a) * (scaled - i as f32)) as u8
    });
    RGBColor(rgb[0], rgb[1], rgb[2])
}
fn x(col: usize, count: usize) -> i32 {
    LEFT + ((RIGHT - LEFT) as usize * col / count) as i32
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.into()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}
fn png(path: &Path, height: u32, pixels: &[u8]) -> Result<(), OxitoneError> {
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path).map_err(io_error)?),
        WIDTH,
        height,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(io_error)?;
    writer.write_image_data(pixels).map_err(io_error)?;
    writer.finish().map_err(io_error)
}

pub(super) fn draw(
    path: &Path,
    title: &str,
    focus: &Measurement,
    rows: &[&Measurement],
    score: &Score,
    t: &Timeline,
    overview: bool,
    mode: Option<&str>,
) -> Result<(), OxitoneError> {
    let mut tracks: Vec<_> = score
        .tracks
        .values()
        .filter(|a| overview && a.columns.iter().any(|v| *v > 0))
        .collect();
    tracks.sort_by_key(|a| std::cmp::Reverse(a.columns.iter().filter(|v| **v > 0).count()));
    tracks.truncate(8);
    let track_height = if tracks.is_empty() {
        0
    } else {
        30 + tracks.len() as i32 * 19
    };
    let height = 579 + rows.len() as u32 * 24 + track_height as u32;
    let mut pixels = vec![0; WIDTH as usize * height as usize * 3];
    {
        let area = BitMapBackend::with_buffer(&mut pixels, (WIDTH, height)).into_drawing_area();
        area.fill(&RGBColor(250, 250, 247)).map_err(io_error)?;
        text(&area, 32, 13, short(title, 80), 29)?;
        text(
            &area,
            32,
            54,
            format!(
                "Bars {}–{}   |   {:.3}–{:.3} s   |   {} Hz stereo{}",
                t.bars[0],
                t.last_bar,
                t.start as f64 / t.rate as f64,
                t.end as f64 / t.rate as f64,
                t.rate,
                mode.map(|s| format!("   |   {s}")).unwrap_or_default()
            ),
            18,
        )?;
        text(
            &area,
            LEFT,
            84,
            format!("{}   ·   stereo spectrum (dBFS)", short(&focus.name, 72)),
            17,
        )?;
        let grid = &focus
            .spectrum
            .as_ref()
            .expect("figure focus has spectrum")
            .grid;
        for (i, col) in grid.iter().enumerate() {
            for (b, &power) in col.iter().enumerate() {
                let db = 10. * power.max(1e-16).log10();
                let top = BOTTOM - ((BOTTOM - TOP) as usize * (b + 1) / BANDS) as i32;
                let bottom = BOTTOM - ((BOTTOM - TOP) as usize * b / BANDS) as i32;
                fill(
                    &area,
                    x(i, grid.len()),
                    top,
                    x(i + 1, grid.len()) - 1,
                    bottom - 1,
                    scale((db - FLOOR) / -FLOOR),
                )?;
            }
        }
        let highest = spectrum::max_hz(t.rate);
        for hz in [40., 100., 500., 2000., 10000.] {
            if hz <= highest {
                let frac = f64::ln(hz / 20.) / f64::ln(highest / 20.);
                text(
                    &area,
                    158,
                    BOTTOM - ((BOTTOM - TOP) as f64 * frac) as i32 - 7,
                    format!("{hz:.0} Hz"),
                    14,
                )?;
            }
        }
        for i in 0..80 {
            fill(&area, 36 + i, 160, 36 + i, 173, scale(i as f32 / 79.))?;
        }
        text(&area, 32, 179, "-84        0 dBFS", 14)?;
        let mut last = -1000;
        for (&frame, bar) in t.edges.iter().zip(&t.bars) {
            let at = LEFT
                + (((frame - t.start) as f64 / (t.end - t.start) as f64) * f64::from(RIGHT - LEFT))
                    as i32;
            if at - last < 70 || at > RIGHT - 22 {
                continue;
            }
            text(&area, at, BOTTOM + 3, format!("{bar}"), 15)?;
            last = at;
        }
        text(&area, 32, BOTTOM + 3, "Project bar", 15)?;
        let mut next_label = LEFT;
        for (frame, label) in &t.markers {
            let at = LEFT
                + ((frame.saturating_sub(t.start) as f64 / (t.end - t.start) as f64)
                    * f64::from(RIGHT - LEFT)) as i32;
            if at < next_label || at > RIGHT - 25 {
                continue;
            }
            let label = short(label, ((RIGHT - at) / 9).clamp(3, 32) as usize);
            text(&area, at, BOTTOM + 26, &label, 14)?;
            next_label = at + label.chars().count() as i32 * 9 + 18;
        }
        score_panel::draw(&area, focus, score, t.columns)?;
        if !tracks.is_empty() {
            text(&area, 32, 498, "Track activity", 18)?;
            text(&area, LEFT, 498, "Scheduled notes and sample clips", 16)?;
            for (i, a) in tracks.iter().enumerate() {
                let y = 525 + i as i32 * 19;
                text(&area, 12, y, short(&a.name, 28), 14)?;
                for (j, &v) in a.columns.iter().enumerate() {
                    let color = if v == 0 {
                        RGBColor(230, 237, 233)
                    } else {
                        RGBColor(33, 163 - v / 4, 131)
                    };
                    fill(
                        &area,
                        x(j, t.columns),
                        y,
                        x(j + 1, t.columns) - 1,
                        y + 13,
                        color,
                    )?;
                }
            }
        }
        text(&area, 32, 503 + track_height, "Measured output", 19)?;
        text(
            &area,
            LEFT,
            503 + track_height,
            "Stereo RMS per time column   ·   fixed scale -72 to 0 dBFS",
            17,
        )?;
        for (i, s) in rows.iter().enumerate() {
            let y = 536 + track_height + i as i32 * 24;
            text(&area, 12, y + 1, short(&s.name, 28), 14)?;
            for (j, v) in s.columns.iter().enumerate() {
                let k = ((v.rms().unwrap_or(-100.) + 72.) / 72.).clamp(0., 1.);
                fill(
                    &area,
                    x(j, t.columns),
                    y,
                    x(j + 1, t.columns) - 1,
                    y + 19,
                    RGBColor(
                        (20. + 140. * k) as u8,
                        (35. + 190. * k) as u8,
                        (48. + 80. * k) as u8,
                    ),
                )?;
            }
        }
        area.present().map_err(io_error)?;
    }
    png(path, height, &pixels)
}
