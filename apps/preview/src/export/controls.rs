//! Render rate and format-specific codec parameter rows for the Export Audio modal.
use crate::{app::preview::Preview, export::state::ExportUi, ui::theme::Theme, ui::tokens::font};
use gpui::{prelude::*, *};
use oxitone_core::wire::AudioExportFormat;
use oxitone_render::{BitDepth, DitherMode};

pub(crate) fn field_label(t: Theme, text: &str) -> Div {
    div()
        .w(px(118.))
        .flex_shrink_0()
        .text_size(px(font::SMALL))
        .text_color(rgb(t.muted))
        .child(text.to_owned())
}

const SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

pub(crate) fn rate_row(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let selected = this.document.export.sample_rate;
    let custom = this
        .project
        .as_ref()
        .map(|p| p.snapshot.sample_rate)
        .filter(|rate| !SAMPLE_RATES.contains(rate));
    let mut options = div().flex().flex_1().min_w_0().flex_wrap().gap_2();
    for rate in SAMPLE_RATES.into_iter().chain(custom) {
        options = options.child(
            t.tool(
                format!("export-sr-{rate}"),
                (f64::from(rate) / 1000.).to_string(),
                selected == rate,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.document.export.running {
                    this.document.export.sample_rate = rate;
                    cx.notify();
                }
            })),
        );
    }
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(t, "Render rate (kHz)"))
        .child(options)
}

pub(crate) fn codec_row(exp: &ExportUi, t: Theme, cx: &mut Context<Preview>) -> Div {
    match exp.format {
        AudioExportFormat::Wav | AudioExportFormat::Flac => {
            let mut row = div()
                .flex()
                .items_center()
                .gap_2()
                .child(field_label(t, "Bit depth / Dither"));
            for (bd, lbl) in [
                (BitDepth::Pcm16, "16-bit"),
                (BitDepth::Pcm24, "24-bit"),
                (BitDepth::Float32, "32-bit float"),
            ] {
                if exp.format == AudioExportFormat::Flac && bd == BitDepth::Float32 {
                    continue;
                }
                row = row.child(
                    t.tool(format!("export-bd-{lbl}"), lbl, exp.bit_depth() == bd)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.document.export.running {
                                this.document.export.set_bit_depth(bd);
                                cx.notify();
                            }
                        })),
                );
            }
            if exp.bit_depth() != BitDepth::Float32 {
                row = row.child(
                    t.tool(
                        "export-dither",
                        if exp.dither == DitherMode::Tpdf {
                            "TPDF"
                        } else {
                            "No dither"
                        },
                        exp.dither == DitherMode::Tpdf,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.document.export.running {
                            this.document.export.dither = match this.document.export.dither {
                                DitherMode::Tpdf => DitherMode::None,
                                DitherMode::None => DitherMode::Tpdf,
                            };
                            cx.notify();
                        }
                    })),
                );
            }
            if exp.format == AudioExportFormat::Flac {
                for (lvl, lbl) in [(0_u8, "Fast 0"), (5, "Mid 5"), (8, "Best 8")] {
                    row = row.child(
                        t.tool(
                            format!("export-flac-{lvl}"),
                            lbl,
                            exp.compression_level == lvl,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.document.export.running {
                                this.document.export.compression_level = lvl;
                                cx.notify();
                            }
                        })),
                    );
                }
            }
            row
        }
        AudioExportFormat::Ogg => {
            let mut row = div()
                .flex()
                .items_center()
                .gap_2()
                .child(field_label(t, "Vorbis VBR"));
            for q in [0.4, 0.6, 0.8, 1.0] {
                let lbl = format!("Q {q:.1}");
                row = row.child(
                    t.tool(
                        format!("export-ogg-{q:.1}"),
                        lbl,
                        (exp.ogg_quality - q).abs() < 0.05,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.document.export.running {
                            this.document.export.ogg_quality = q;
                            cx.notify();
                        }
                    })),
                );
            }
            row
        }
        AudioExportFormat::Mp3 | AudioExportFormat::M4a | AudioExportFormat::Aac => {
            let mut row = div()
                .flex()
                .items_center()
                .gap_2()
                .child(field_label(t, "Bitrate"));
            for kbps in [128_u32, 192, 256, 320] {
                let active = exp.bitrate_kbps == kbps
                    && (exp.format != AudioExportFormat::Mp3 || exp.mp3_vbr.is_none());
                row = row.child(
                    t.tool(format!("export-br-{kbps}"), format!("{kbps}k"), active)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.document.export.running {
                                this.document.export.mp3_vbr = None;
                                this.document.export.bitrate_kbps = kbps;
                                cx.notify();
                            }
                        })),
                );
            }
            if exp.format == AudioExportFormat::Mp3 {
                row = row.child(
                    t.tool("export-mp3-v0", "VBR V0", exp.mp3_vbr == Some(0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.document.export.running {
                                this.document.export.mp3_vbr = Some(0);
                                cx.notify();
                            }
                        })),
                );
            }
            row
        }
    }
}
