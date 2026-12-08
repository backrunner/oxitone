use super::{relative, tab_order};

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
