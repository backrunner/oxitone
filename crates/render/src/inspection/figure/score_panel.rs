use super::{fill, text, x, Canvas, Measurement, Score, LEFT, RIGHT};
use oxitone_core::OxitoneError;
use plotters::style::RGBColor;

pub(super) fn draw(
    area: &Canvas<'_>,
    focus: &Measurement,
    score: &Score,
    columns: usize,
) -> Result<(), OxitoneError> {
    let top = 402;
    fill(area, LEFT, top, RIGHT, top + 80, RGBColor(230, 237, 233))?;
    if let Some(id) = focus.tap["clipId"].as_str() {
        text(area, 32, top + 8, "Sample clip", 19)?;
        text(area, 32, top + 34, "Scheduled placement", 15)?;
        if let Some(range) = score.clip_columns.get(id) {
            fill(
                area,
                x(*range.start(), columns),
                top + 24,
                x(range.end() + 1, columns) - 1,
                top + 56,
                RGBColor(20, 108, 116),
            )?;
        }
        return Ok(());
    }
    let scoped = focus.tap["channelId"]
        .as_str()
        .and_then(|id| score.channel_pitches.get(id));
    let (title, legend, roll) = match scoped {
        Some(roll) => ("Channel score", "MIDI 0–127 · all feeding tracks", roll),
        None => ("Project score", "MIDI 0–127 · all tracks", &score.pitches),
    };
    text(area, 32, top + 8, title, 19)?;
    text(area, 32, top + 34, legend, 15)?;
    for (i, col) in roll.iter().enumerate() {
        for (pitch, &velocity) in col.iter().enumerate().filter(|(_, v)| **v > 0) {
            let y = top + 79 - (pitch * 79 / 127) as i32;
            fill(
                area,
                x(i, columns),
                y,
                x(i + 1, columns) - 1,
                y + 1,
                RGBColor(20, 138 - velocity / 4, 116),
            )?;
        }
    }
    Ok(())
}
