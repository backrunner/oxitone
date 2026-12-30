use super::Rows;

#[test]
fn sparse_search_and_live_filters_keep_descriptor_indices() {
    let rows = Rows::Contiguous(2..4098);
    assert_eq!(rows.len(), 4096);
    assert_eq!(rows.source(0), 2);
    assert_eq!(rows.source(4095), 4097);
    let results = rows.keeping(|id| matches!(id, 2 | 50 | 4097));
    let chosen = results.keeping(|id| id != 50);
    assert_eq!(chosen.len(), 2);
    assert_eq!((chosen.source(0), chosen.source(1)), (2, 4097));
    assert!(chosen.keeping(|_| false).is_empty());
    assert_eq!(results.len(), 3);
}
