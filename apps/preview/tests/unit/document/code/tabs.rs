use super::{next_module, relative, tab_labels, tab_order};

#[test]
fn short_labels_disambiguate_only_duplicate_names() {
    let files = [
        "oxitone.json",
        "src/song.ts",
        "src/beat.ts",
        "a/beat.ts",
        "src/part-1.ts",
    ]
    .map(|p| format!("/p/{p}"));
    let ordered = tab_order(
        files.to_vec(),
        Some("/p/src/song.ts"),
        Some("/p/src/part-1.ts"),
    );
    assert_eq!(
        tab_labels(&ordered, "/p"),
        [
            "song.ts",
            "part-1.ts",
            "src/beat.ts",
            "a/beat.ts",
            "oxitone.json"
        ]
    );
}

#[test]
fn modules_are_created_next_to_the_entry_without_colliding_with_existing_tabs() {
    let files = [
        "/p/oxitone.json",
        "/p/src/song.ts",
        "/p/src/Part-1.ts",
        "/p/src/part-3.ts",
    ];
    assert_eq!(
        next_module("/p/src/song.ts", files.iter()).as_deref(),
        Some("/p/src/part-2.ts")
    );
    assert_eq!(
        next_module("/p/other/entry.mts", files.iter()).as_deref(),
        Some("/p/other/part-1.ts")
    );
    assert_eq!(
        next_module("/p/entry.ts", files.iter()).as_deref(),
        Some("/p/part-1.ts")
    );
}

#[test]
fn entry_and_open_file_lead_the_tabs() {
    let paths = vec!["/p/a.ts".into(), "/p/full/b.ts".into(), "/p/main.ts".into()];
    assert_eq!(
        tab_order(paths.clone(), Some("/p/main.ts"), Some("/p/full/b.ts")),
        ["/p/main.ts", "/p/full/b.ts", "/p/a.ts"]
    );
    assert_eq!(
        tab_order(paths, Some("/p/main.ts"), Some("/p/main.ts"))[0],
        "/p/main.ts"
    );
    assert_eq!(relative("/p/full/b.ts", "/p"), "full/b.ts");
    assert_eq!(relative("/x/c.ts", "/p"), "/x/c.ts");
}
