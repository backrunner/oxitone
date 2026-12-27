//! Multi-format audio export modal (WAV, FLAC, MP3, OGG, M4A, AAC).
use crate::{
    app::preview::{alpha, Preview},
    export::controls::{codec_row, field_label},
    export::state::format_label,
    ui::icons::Icon,
    ui::tokens::font,
};
use gpui::{prelude::*, *};
use oxitone_core::wire::{AudioExportFormat, ResampleQuality};
use oxitone_render::{RenderReport, StemMode};

const FORMATS: [AudioExportFormat; 6] = [
    AudioExportFormat::Wav,
    AudioExportFormat::Flac,
    AudioExportFormat::Mp3,
    AudioExportFormat::Ogg,
    AudioExportFormat::M4a,
    AudioExportFormat::Aac,
];

const SAMPLE_RATES: [(u32, &str); 6] = [
    (44_100, "44.1 kHz"),
    (48_000, "48 kHz"),
    (88_200, "88.2 kHz"),
    (96_000, "96 kHz"),
    (176_400, "176.4 kHz"),
    (192_000, "192 kHz"),
];

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let exp = &this.document.export;
    let busy = exp.running;
    let header = div()
        .h(px(38.))
        .px_4()
        .border_b_1()
        .border_color(rgb(t.border))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(font::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Export Audio"),
        )
        .child(
            t.icon_button("export-close", Icon::Close, "Close")
                .on_click(cx.listener(|this, _, window, cx| {
                    if !this.document.export.running {
                        this.document.export.open = false;
                        this.document.export.editing_path = false;
                        this.workspace_focus.focus(window, cx);
                        cx.notify();
                    }
                })),
        );

    let mut format_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Format"));
    for fmt in FORMATS {
        let lbl = format_label(fmt);
        format_row = format_row.child(
            t.tool(format!("export-fmt-{lbl}"), lbl, exp.format == fmt)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.set_format(fmt);
                        cx.notify();
                    }
                })),
        );
    }

    let mut rate_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Sample rate"));
    rate_row = rate_row.flex_wrap();
    let project_rate = this.project.as_ref().map(|p| p.snapshot.sample_rate);
    let custom = project_rate.filter(|rate| !SAMPLE_RATES.iter().any(|(sr, _)| sr == rate));
    let rates = SAMPLE_RATES
        .into_iter()
        .map(|(sr, label)| (sr, label.to_owned()))
        .chain(custom.map(|sr| (sr, format!("{sr} Hz"))));
    for (sr, lbl) in rates {
        rate_row = rate_row.child(
            t.tool(format!("export-sr-{sr}"), lbl, exp.sample_rate == sr)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.sample_rate = sr;
                        cx.notify();
                    }
                })),
        );
    }

    let codec_controls = codec_row(exp, t, cx);

    let mut resample_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Resampling"));
    for (rq, lbl) in [
        (ResampleQuality::Sinc64, "64-sinc"),
        (ResampleQuality::Sinc256, "256-sinc"),
        (ResampleQuality::Sinc512, "512-sinc"),
    ] {
        resample_row = resample_row.child(
            t.tool(format!("export-rq-{lbl}"), lbl, exp.resample_quality == rq)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.resample_quality = rq;
                        cx.notify();
                    }
                })),
        );
    }

    let mut stems_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Export"));
    for (st, lbl) in [
        (StemMode::None, "Master"),
        (StemMode::Tracks, "Tracks"),
        (StemMode::MixerChannels, "Mixer buses"),
    ] {
        stems_row = stems_row.child(
            t.tool(format!("export-stems-{lbl}"), lbl, exp.stems == st)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.set_stems(st);
                        cx.notify();
                    }
                })),
        );
    }

    let path_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Destination"))
        .child(
            t.display()
                .id("export-path-field")
                .flex_1()
                .min_w_0()
                .h(px(30.))
                .px_2()
                .when(exp.editing_path, |d| d.border_color(rgb(t.accent)))
                .child(
                    div()
                        .truncate()
                        .text_size(px(font::SMALL))
                        .child(exp.output_path.clone()),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.editing_path = true;
                        cx.notify();
                    }
                })),
        )
        .child(
            t.button("export-choose", "Choose…")
                .on_click(cx.listener(|this, _, _, cx| this.choose_export_path(cx))),
        );

    let mut body = div()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(format_row)
        .child(rate_row)
        .child(codec_controls)
        .child(resample_row)
        .child(stems_row)
        .child(path_row);
    if let Some(err) = &exp.error {
        body = body.child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.danger))
                .child(err.clone()),
        );
    } else if let Some((status, levels)) = exp.report.as_ref().and_then(report_labels) {
        body = body.child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.accent))
                .child(div().child(status))
                .child(div().child(levels)),
        );
    }

    let footer = div()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(rgb(t.border))
        .flex()
        .justify_end()
        .gap_2()
        .child(
            t.button("export-cancel", "Close")
                .on_click(cx.listener(|this, _, window, cx| {
                    if !this.document.export.running {
                        this.document.export.open = false;
                        this.document.export.editing_path = false;
                        this.workspace_focus.focus(window, cx);
                        cx.notify();
                    }
                })),
        )
        .child(
            t.primary("export-start", if busy { "Rendering…" } else { "Export" })
                .opacity(if busy { 0.5 } else { 1.0 })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.start_export(cx);
                    cx.notify();
                })),
        );

    div()
        .id("export-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(alpha(0, 0.4))
        .flex()
        .items_center()
        .justify_center()
        .child(
            t.dialog()
                .w(px(580.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(header)
                .child(body)
                .child(footer),
        )
}

fn report_labels(report: &RenderReport) -> Option<(String, String)> {
    let master = report.files.iter().find(|file| file.stem.is_none())?;
    let format = format_label(master.format);
    let rate = master.sample_rate;
    let count = report.files.len();
    let status = if count == 1 {
        format!("Last export · {format} · {rate} Hz")
    } else {
        format!("Last export · {count} files · {format} master · {rate} Hz")
    };
    let levels = format!(
        "Before encoding · Peak {:.1} dBFS · True peak {:.1} dBTP · {:.1} LUFS",
        master.peak_dbfs, master.true_peak_dbfs, master.integrated_lufs,
    );
    Some((status, levels))
}

#[cfg(test)]
#[path = "../../tests/unit/export/dialog.rs"]
mod tests;
