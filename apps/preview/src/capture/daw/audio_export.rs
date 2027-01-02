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
    edit_stage: u8,
    revision: super::export_source::Revision,
    launched: bool,
    saving: bool,
    done: bool,
}

impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.done
            || super::track_export::requested()
            || std::env::var_os("OXITONE_PREVIEW_CAPTURE_EXPORT").is_none()
    }

    pub(super) fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() {
            return;
        }
        let requested = std::env::var("OXITONE_PREVIEW_CAPTURE_EXPORT").unwrap();
        let revision = requested == "wav";
        if revision && !self.revision.ready(view, window, cx) {
            return;
        }
        let Some(dir) = &self.output else {
            self.output = Some(tempfile::tempdir().unwrap());
            if !revision {
                window.dispatch_action(Box::new(ExportAudio), cx);
            }
            return;
        };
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
        if format == Format::Wav && !self.launched {
            let original = dir.path().join("初稿.02.wav").display().to_string();
            match self.edit_stage {
                0 => view.update(cx, |v, cx| {
                    v.document.export.output_path = original;
                    v.edit_export_path(window, cx);
                }),
                1 | 4 => {
                    assert!(state.editing_path(window, cx));
                    for c in "mix".chars() {
                        window.dispatch_keystroke(
                            Keystroke {
                                modifiers: Modifiers::none(),
                                key: c.to_string(),
                                key_char: Some(c.to_string()),
                            },
                            cx,
                        );
                    }
                }
                2 | 5 => {
                    assert_eq!(state.output_path, path.display().to_string());
                    let key = if self.edit_stage == 2 {
                        "escape"
                    } else {
                        "enter"
                    };
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                }
                3 => {
                    assert_eq!(state.output_path, original);
                    assert!(!state.editing_path(window, cx));
                    view.update(cx, |v, cx| v.edit_export_path(window, cx));
                }
                _ => {
                    assert_eq!(state.output_path, path.display().to_string());
                    assert!(!state.editing_path(window, cx));
                }
            }
            if self.edit_stage < 6 {
                self.edit_stage += 1;
                return;
            }
        }
        let state = &view.read(cx).document.export;
        if !self.launched {
            if format == Format::Wav {
                assert_eq!(state.format, Format::Wav);
                std::fs::write(&path, b"previous master").unwrap();
            }
            view.update(cx, |v, cx| {
                let export = &mut v.document.export;
                export.set_format(format);
                if custom || revision {
                    assert_eq!(export.sample_rate, render_rate);
                } else {
                    export.sample_rate = render_rate;
                }
                if format != Format::Wav {
                    export.output_path = path.display().to_string();
                }
                v.start_export(cx);
                assert!(v.document.export.running);
            });
            self.launched = true;
            return;
        }
        if state.running {
            return;
        }
        if self.saving {
            let s = view.read(cx);
            let doc = s.document.view.as_ref().unwrap();
            if !s.document_ready() || doc.modified || doc.saved_revision != doc.revision as i64 {
                return;
            }
            self.done = true;
            return;
        }
        assert!(state.error.is_none(), "export failed: {:?}", state.error);
        let files = &state.report.as_ref().expect("missing export report").files;
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(file.format, format);
        let path = if format == Format::Wav {
            assert_eq!(std::fs::read(path).unwrap(), b"previous master");
            dir.path().join("mix-2.wav")
        } else {
            path
        };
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
        if revision {
            // The export used a valid, unsaved draft. Now save the disposable fixture
            // so that the native window can close and the caller can reopen that draft.
            assert!(view.read(cx).document.view.as_ref().unwrap().modified);
            self.saving = true;
            view.update(cx, |v, cx| v.save_with_code(cx));
        } else {
            self.done = true;
        }
    }
}
