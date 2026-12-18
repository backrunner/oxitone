use super::*;

#[test]
fn archive_export_uses_the_durable_stem_and_keeps_unicode() {
    let archive = Some(Path::new("/Music/夜 航.02.oxi"));
    assert_eq!(
        default_path(archive, "/tmp/unpacked", Some("Demo"), Some("wav")),
        Path::new("/Music/夜 航.02.wav")
    );
    assert_eq!(
        default_path(archive, "/tmp/unpacked", None, None),
        Path::new("/Music/夜 航.02-stems")
    );
    assert_eq!(
        default_path(None, "/Music", Some("A/B"), Some("flac")),
        Path::new("/Music/A_B.flac")
    );
}

#[test]
fn archive_export_rejects_private_destinations_and_project_files() {
    let parent = tempfile::tempdir().unwrap();
    let working = tempfile::tempdir_in(parent.path()).unwrap();
    let root = working.path().canonicalize().unwrap();
    let check = |path: &Path| check_output(path, Some(&root));
    assert!(check(&root.join("many/more/song.wav")).is_err());
    assert!(check(&parent.path().join("Song.OXI")).is_err());
    assert!(check(&parent.path().join("Song.wav")).is_ok());
    #[cfg(unix)]
    {
        let alias = parent.path().join("alias");
        std::os::unix::fs::symlink(&root, &alias).unwrap();
        assert!(check(&alias.join("track.wav")).is_err());
        assert!(check(&alias).is_err());
    }
}
