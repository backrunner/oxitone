use super::*;
use crate::document::wire::SourceFile;
use serde_json::json;

#[test]
fn suggest_copies_beside_the_user_file_without_exposing_workspaces() {
    let mut doc: DocumentView = serde_json::from_value(json!({
        "projectRoot":"/Music/Remix.2", "entry":"/Music/Remix.2/夜 航.ts", "sessionId":"song",
        "revision":1, "acceptedRevision":1, "savedRevision":1,
        "status":"ready", "modified":false, "saving":false, "sites":[], "automationSites":[],
        "configurationSites":[], "rackSites":[], "files":[], "conflicts":[], "plugins":[]
    }))
    .unwrap();
    assert_eq!(
        doc.copy_destination().unwrap(),
        (Path::new("/Music/Remix.2"), "夜 航.oxi".into())
    );
    doc.files.push(SourceFile {
        path: "/Music/Remix.2/oxitone.json".into(),
        text: "{}".into(),
    });
    assert_eq!(
        doc.copy_destination().unwrap(),
        (Path::new("/Music"), "Remix.2.oxi".into())
    );
    doc.archive_path = Some("/Demo/Song 1.oxi".into());
    assert_eq!(doc.durable_location(), Path::new("/Demo/Song 1.oxi"));
    assert_eq!(
        doc.copy_destination().unwrap(),
        (Path::new("/Demo"), "Song 1 Copy.oxi".into())
    );
}
