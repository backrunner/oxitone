use super::*;

fn fixture() -> Index {
    let mut index = Index::default();
    index.rebuild(
        "/p",
        Some("/p/src/start.ts"),
        [
            "/p/oxitone.json",
            "/p/src/start.ts",
            "/p/src/第一首/parts/a.ts",
            "/p/src/第二首/a.ts",
            "/p/src/a.ts",
        ]
        .into_iter(),
    );
    index
}

fn labels(index: &Index) -> Vec<(&str, usize)> {
    (0..index.len())
        .map(|i| {
            let row = index.row(i).unwrap();
            (row.label.as_str(), row.depth)
        })
        .collect()
}

#[test]
fn directory_first_entry_first_and_exact_paths_for_duplicate_names() {
    let mut index = fixture();
    assert_eq!(
        labels(&index),
        [
            ("src", 0),
            ("第一首", 1),
            ("parts", 2),
            ("a.ts", 3),
            ("第二首", 1),
            ("a.ts", 2),
            ("start.ts", 1),
            ("a.ts", 1),
            ("oxitone.json", 0),
        ]
    );
    assert!(index.row(6).unwrap().entry);
    for path in [
        "/p/src/第一首/parts/a.ts",
        "/p/src/第二首/a.ts",
        "/p/src/a.ts",
    ] {
        index.reveal(path);
        assert_eq!(index.navigate("enter").as_deref(), Some(path));
    }
}

#[test]
fn keyboard_folding_and_external_reveal_open_only_requested_ancestors() {
    let mut index = fixture();
    index.navigate("right");
    index.navigate("left");
    assert_eq!(index.len(), 7);
    index.navigate("left");
    assert_eq!(index.cursor, 0);
    index.navigate("space");
    assert_eq!(labels(&index), [("src", 0), ("oxitone.json", 0)]);
    index.reveal("/p/src/第二首/a.ts");
    assert_eq!(index.len(), 7);
    assert_eq!(
        index.navigate("enter").as_deref(),
        Some("/p/src/第二首/a.ts")
    );
    index.navigate("end");
    index.navigate("down");
    assert_eq!(index.navigate("enter").as_deref(), Some("/p/oxitone.json"));
    index.navigate("home");
    index.navigate("up");
    assert_eq!(index.cursor, 0);
}

#[test]
fn refresh_preserves_folds_and_discards_removed_directories() {
    let mut index = fixture();
    index.navigate("left");
    index.rebuild(
        "/p",
        None,
        ["/p/src/part-1.ts", "/p/oxitone.json"].into_iter(),
    );
    assert_eq!(index.len(), 2);
    index.rebuild("/p", None, std::iter::empty());
    assert_eq!(index.navigate("down"), None);
    index.rebuild("/p", None, ["/p/src/part-2.ts"].into_iter());
    assert_eq!(index.len(), 2);
}

#[test]
fn keyboard_target_survives_inserting_an_earlier_folder_and_changing_the_entry() {
    let mut index = fixture();
    let path = "/p/src/第二首/a.ts";
    index.reveal(path);
    let cursor = index.cursor;
    let paths = [
        "/p/src/00/a.ts",
        "/p/src/第一首/parts/a.ts",
        "/p/src/第二首/b.ts",
        path,
        "/p/song.ts",
    ];
    index.rebuild("/p", Some("/p/src/第二首/b.ts"), paths.into_iter());
    assert_ne!(index.cursor, cursor);
    assert_eq!(index.navigate("enter").as_deref(), Some(path));
    index.rebuild("/p", Some(path), paths.into_iter());
    assert_eq!(index.navigate("enter").as_deref(), Some(path));
    assert!(index.row(index.cursor).unwrap().entry);
}

#[test]
fn quick_open_finds_collapsed_paths_and_restores_the_tree() {
    let mut index = fixture();
    index.navigate("left");
    let closed = [("src", 0), ("oxitone.json", 0)];
    assert_eq!(labels(&index), closed);
    index.navigate("end");
    index.search(Some("A.TS  第".into()));
    assert_eq!(index.len(), 2);
    index.navigate("down");
    assert_eq!(
        index.navigate("enter").as_deref(),
        Some("/p/src/第二首/a.ts")
    );
    index.search(Some("PARTS  a.ts".into()));
    assert_eq!(index.len(), 1);
    assert_eq!(
        index.navigate("enter").as_deref(),
        Some("/p/src/第一首/parts/a.ts")
    );
    index.search(Some("no-such-file".into()));
    assert_eq!(index.len(), 0);
    assert_eq!(index.navigate("enter"), None);
    assert_eq!(index.navigate("down"), None);
    index.search(Some(String::new()));
    assert_eq!(index.len(), 5);
    index.search(None);
    assert_eq!(labels(&index), closed);
    assert_eq!(index.navigate("enter").as_deref(), Some("/p/oxitone.json"));
}

#[test]
#[ignore = "release UI file navigation microbenchmark"]
fn benchmark_project_file_search() {
    use std::{hint::black_box, time::Instant};
    for count in [64, 1_024, 4_096] {
        let files: Vec<_> = (0..count)
            .map(|id| format!("/project/src/group-{}/part-{id}.ts", id / 32))
            .collect();
        let mut index = Index::default();
        let mut samples = Vec::new();
        let mut rebuild = Vec::new();
        for round in 0..110 {
            let start = Instant::now();
            index.rebuild(
                "/project",
                Some(&files[0]),
                files.iter().map(String::as_str),
            );
            let build_us = start.elapsed().as_secs_f64() * 1e6;
            let start = Instant::now();
            index.search(Some(format!("part-{} group", (round + 1) % count)));
            let search_us = start.elapsed().as_secs_f64() * 1e6;
            assert!(black_box(index.len()) > 0);
            index.search(None);
            if round >= 10 {
                rebuild.push(build_us);
                samples.push(search_us);
            }
        }
        for (name, mut data) in [("file-index", rebuild), ("file-filter", samples)] {
            data.sort_by(f64::total_cmp);
            eprintln!(
                "{}",
                serde_json::json!({
                    "operation": name, "files": count, "unit": "us", "samples": data.len(),
                    "p50": data[49], "p95": data[94], "p99": data[98],
                })
            );
        }
    }
}
