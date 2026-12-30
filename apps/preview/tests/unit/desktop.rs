use super::{actions::destination, finder_document, Action, Template};
use std::path::PathBuf;

#[test]
fn only_local_archive_urls_enter_the_finder_open_queue() {
    assert_eq!(
        finder_document("file:///Users/Artist/Tape%20%23%201.OXI"),
        Some(PathBuf::from("/Users/Artist/Tape # 1.OXI"))
    );
    for url in [
        "file:///tmp/song.ts",
        "https://x.invalid/music.oxi",
        "file://example.com/song.oxi",
        "file:///tmp/song.oxi?query",
        "invalid",
    ] {
        assert!(finder_document(url).is_none());
    }
}

#[test]
fn drop_uses_the_same_project_resolution_as_open_and_requires_one_item() {
    use super::actions::dropped_project;
    for name in [
        "Session.oxi",
        "Session.OXI",
        "entry.ts",
        "song.mts",
        "/music/oxitone.json",
    ] {
        let file = PathBuf::from(name);
        assert_eq!(
            dropped_project(std::slice::from_ref(&file)),
            destination(Action::Open, file.clone())
        );
    }
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().to_path_buf();
    assert_eq!(
        dropped_project(std::slice::from_ref(&folder)),
        Ok(folder.clone())
    );
    assert!(dropped_project(&[]).is_err());
    assert!(dropped_project(&[folder, "Second.oxi".into()]).is_err());
    assert!(dropped_project(&["demo.wav".into()]).is_err());
}

#[test]
fn both_new_formats_honor_the_template_without_affecting_open_or_demo() {
    for action in [Action::New, Action::Folder] {
        assert_eq!(Template::default().command(action), "create");
        assert_eq!(Template::Empty.command(action), "create-empty");
    }
    for template in [Template::Starter, Template::Empty] {
        assert_eq!(template.command(Action::Open), "open");
        assert_eq!(template.command(Action::Demo), "demo");
    }
}

#[test]
fn projects_use_a_single_extension_and_support_ts_directories() {
    let resolve = |action, path: &str| destination(action, PathBuf::from(path));
    assert_eq!(
        resolve(Action::New, "Song.v1").unwrap(),
        PathBuf::from("Song.v1.oxi")
    );
    assert_eq!(
        resolve(Action::Demo, "Song.OXI").unwrap(),
        PathBuf::from("Song.OXI")
    );
    assert_eq!(
        resolve(Action::Open, "/scores/oxitone.json").unwrap(),
        PathBuf::from("/scores")
    );
    assert_eq!(
        resolve(Action::Folder, "Song").unwrap(),
        PathBuf::from("Song")
    );
    assert!(resolve(Action::Folder, "Song.oxi").is_err());
    assert!(resolve(Action::Open, "sample.wav").is_err());
    assert!(resolve(Action::Open, "types.d.ts").is_err());
    assert!(resolve(Action::Open, "types.d.mts").is_err());
}
