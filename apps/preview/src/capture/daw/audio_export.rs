//! Exercise the native Export Audio action, background render and visible
//! report on the disposable DAW fixture. Never reuse a user destination.

use crate::{
    app::{native_menu::ExportAudio, preview::Preview},
    export::state::format_extension,
};
use gpui::*;
use oxitone_core::wire::AudioExportFormat as Format;
use oxitone_render::{BitDepth, DitherMode};

#[derive(Default)]
pub(super) struct Smoke {
    output: Option<tempfile::TempDir>,
    launched: bool,
    done: bool,
}

impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.done || std::env::var_os("OXITONE_PREVIEW_CAPTURE_EXPORT").is_none()
    }

    pub(super) fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() {
            return;
        }
        let Some(dir) = &self.output else {
            self.output = Some(tempfile::tempdir().unwrap());
            window.dispatch_action(Box::new(ExportAudio), cx);
            return;
        };
        let requested = std::env::var("OXITONE_PREVIEW_CAPTURE_EXPORT").unwrap();
        let custom = requested == "flac-custom";
        let extension = if custom { "flac" } else { &requested };
        let render_rate = if custom { 96_001 } else { 96_000 };
        let format = [
            Format::Wav,
            Format::Flac,
            Format::Mp3,
            Format::Ogg,
            Format::M4a,
            Format::Aac,
        ]
        .into_iter()
        .find(|f| format_extension(*f) == extension)
        .expect("set OXITONE_PREVIEW_CAPTURE_EXPORT to a supported extension");
        let path = dir.path().join(format!("mix.{extension}"));
        let state = &view.read(cx).document.export;
        assert!(state.open, "Export Audio must open the native modal");
        if !self.launched {
            view.update(cx, |v, cx| {
                let export = &mut v.document.export;
                export.set_format(format);
                if custom {
                    assert_eq!(export.sample_rate, render_rate);
                } else {
                    export.sample_rate = render_rate;
                }
                export.output_path = path.display().to_string();
                v.start_export(cx);
                assert!(v.document.export.running);
            });
            self.launched = true;
            return;
        }
        if state.running {
            return;
        }
        assert!(state.error.is_none(), "export failed: {:?}", state.error);
        let files = &state.report.as_ref().expect("missing export report").files;
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(file.format, format);
        assert_eq!(file.path, path.display().to_string());
        assert!(path.metadata().unwrap().len() > 44);
        assert!(file.duration_seconds > 0.0 && file.true_peak_dbfs.is_finite());
        let (rate, depth, dither, bitrate) = match format {
            Format::Wav => (
                96_000,
                Some(BitDepth::Float32),
                Some(DitherMode::None),
                None,
            ),
            Format::Flac => (
                render_rate,
                Some(BitDepth::Pcm24),
                Some(DitherMode::Tpdf),
                None,
            ),
            Format::Ogg => (96_000, None, None, None),
            Format::Mp3 | Format::M4a | Format::Aac => (48_000, None, None, Some(320.0)),
        };
        assert_eq!(file.sample_rate, rate);
        assert_eq!(file.bit_depth, depth);
        assert_eq!(file.dither, dither);
        assert_eq!(
            file.flac_streamable_subset,
            (format == Format::Flac).then_some(!custom)
        );
        assert_eq!(file.target_bitrate_kbps, bitrate);
        eprintln!("Audio export smoke passed for {requested} at {rate} Hz");
        self.done = true;
    }
}
