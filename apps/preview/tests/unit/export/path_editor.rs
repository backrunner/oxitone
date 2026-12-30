use super::{selection, ExportUi, Path};

#[test]
fn selects_just_the_filename_inside_the_destination() {
    for (path, stems, name) in [
        ("/Sessions.v1/夜航.02.wav", false, "夜航.02"),
        ("片段.02-stems", true, "片段.02"),
        ("Folder/Kit.02", true, "Kit.02"),
        ("Unfinished", false, "Unfinished"),
        ("", false, ""),
        ("folder/", false, ""),
    ] {
        assert_eq!(&path[selection(path, stems)], name);
    }
}

#[test]
fn filename_without_suffix_uses_the_chosen_codec_without_replacing_a_file() {
    let mut exp = ExportUi::default();
    exp.output_path = "夜航".into();
    assert_eq!(exp.to_render_options().path, Path::new("夜航.wav"));
    exp.set_format(oxitone_core::wire::AudioExportFormat::Flac);
    exp.output_path = "演奏".into();
    assert_eq!(exp.to_render_options().path, Path::new("演奏.flac"));
    for invalid in ["", "foo/", ".oxi", "song.ts", "song.wasm"] {
        exp.output_path = invalid.into();
        assert_eq!(exp.to_render_options().path, Path::new(invalid));
    }
}
