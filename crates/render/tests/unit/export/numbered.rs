use super::*;
use crate::render_wav::RenderReport;

#[test]
fn only_the_last_extension_moves_and_stem_directories_keep_their_suffix() {
    for (base, stems, expected) in [
        ("曲.02.wav", false, "曲.02-3.wav"),
        ("rough", false, "rough-3"),
        (".hidden", false, ".hidden-3"),
        ("曲.02-stems", true, "曲.02-3-stems"),
        ("kit.02", true, "kit.02-3"),
    ] {
        let path = Path::new(base);
        assert_eq!(numbered(path, stems, 1), path);
        assert_eq!(numbered(path, stems, 3), Path::new(expected));
    }
}

#[test]
fn an_existing_file_or_directory_cannot_be_replaced_during_encoding() {
    let dir = tempfile::tempdir().unwrap();
    for stems in [false, true] {
        let base = if stems { "take-stems" } else { "take.wav" };
        let mut options = RenderOptions::new(dir.path().join(base));
        options.if_exists = OutputPolicy::Number;
        if stems {
            options.stems = StemMode::Tracks;
        }
        let contents = |path: &Path| {
            if stems {
                path.join("master.wav")
            } else {
                path.to_path_buf()
            }
        };
        let write = |path: &Path, data: &str| {
            if stems {
                fs::create_dir(path).unwrap();
            }
            fs::write(contents(path), data).unwrap();
        };
        render(&options, |staged| {
            assert_eq!(staged.if_exists, OutputPolicy::Replace);
            write(&staged.path, "rendered");
            write(&options.path, "racing");
            Ok(RenderReport {
                files: Vec::new(),
                graph_latency_frames: 0,
            })
        })
        .unwrap();
        assert_eq!(fs::read(contents(&options.path)).unwrap(), b"racing");
        assert_eq!(
            fs::read(contents(&numbered(&options.path, stems, 2))).unwrap(),
            b"rendered"
        );
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
}

#[test]
fn interrupted_encoding_leaves_neither_an_empty_take_nor_a_temporary_directory() {
    let dir = tempfile::tempdir().unwrap();
    let options = RenderOptions::new(dir.path().join("mix.wav"));
    let result = render(&options, |staged| {
        fs::write(&staged.path, b"partial").unwrap();
        Err(io_err(&staged.path, "interrupted"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn numbering_skips_a_different_kind_of_existing_entry() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    fs::create_dir(base.join("mix.wav")).unwrap();
    fs::write(base.join("mix-stems"), b"keep").unwrap();
    for (name, mode) in [("mix.wav", StemMode::None), ("mix-stems", StemMode::Tracks)] {
        let mut options = RenderOptions::new(base.join(name));
        options.if_exists = OutputPolicy::Number;
        options.stems = mode;
        render(&options, |staged| {
            if mode == StemMode::None {
                fs::write(&staged.path, b"take").unwrap();
            } else {
                fs::create_dir(&staged.path).unwrap();
                fs::write(staged.path.join("master.wav"), b"take").unwrap();
            }
            Ok(RenderReport {
                files: Vec::new(),
                graph_latency_frames: 0,
            })
        })
        .unwrap();
    }
    assert!(base.join("mix.wav").is_dir());
    assert_eq!(fs::read(base.join("mix-stems")).unwrap(), b"keep");
    assert_eq!(fs::read(base.join("mix-2.wav")).unwrap(), b"take");
    assert_eq!(
        fs::read(base.join("mix-2-stems/master.wav")).unwrap(),
        b"take"
    );
    assert_eq!(fs::read_dir(base).unwrap().count(), 4);
}
