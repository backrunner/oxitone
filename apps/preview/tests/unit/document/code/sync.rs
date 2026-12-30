use super::*;

fn apply(old: &str, new: &str) -> String {
    let (range, text) = minimal_edit(old, new).unwrap();
    let units: Vec<u16> = old.encode_utf16().collect();
    let mut out: Vec<u16> = units[..range.start].to_vec();
    out.extend(text.encode_utf16());
    out.extend(&units[range.end..]);
    String::from_utf16(&out).unwrap()
}

#[test]
fn minimal_edits_round_trip_and_stay_small() {
    for (old, new) in [
        ("abc", "abXc"),
        ("abc", "ac"),
        ("let a = 1;\n", "let a = 2;\n"),
        ("x 🎹 y", "x 🎹🎚 y"),
        ("a\r\nb", "a\r\nc\r\nb"),
        ("aaaa", "aa"),
        ("", "new"),
        ("old", ""),
    ] {
        assert_eq!(apply(old, new), new, "{old:?} -> {new:?}");
    }
    assert_eq!(minimal_edit("abc", "abXc"), Some((2..2, "X".into())));
    assert_eq!(minimal_edit("x 🎹 y", "x 🎹🎚 y").unwrap().0, 4..4);
    assert_eq!(minimal_edit("same", "same"), None);
    assert_eq!(minimal_edit("a\nb", "a\r\nb"), Some((1..2, "\r\n".into())));
    assert_eq!(minimal_edit("a\r\nb", "a\nb"), Some((1..3, "\n".into())));
}

#[test]
fn typing_back_to_the_baseline_during_a_request_is_not_lost() {
    let mut sync = FileSync::new("a");
    sync.submit("ab");
    assert_eq!(sync.observe("a", "a"), Remote::Unchanged);
    assert!(!sync.synced("a"));
    assert!(
        sync.needs_submit("a"),
        "queue a flush even before the first echo"
    );
    assert_eq!(sync.observe("a", "ab"), Remote::Unchanged);
    assert!(sync.needs_submit("a"));
}

#[test]
fn accepted_submission_and_later_remote_edit_can_arrive_in_one_frame() {
    let mut sync = FileSync::new("a");
    sync.submit("ab");
    sync.accepted();
    assert_eq!(sync.observe("abc", "ab!"), Remote::Conflict);
    assert_eq!(sync.observe("ab", "ab!"), Remote::Adopt);
    assert!(sync.synced("ab!"));
}

#[test]
fn local_typing_submits_and_converges_on_echo() {
    let mut sync = FileSync::new("a");
    assert!(sync.needs_submit("ab"));
    sync.submit("ab");
    assert!(!sync.needs_submit("ab"));
    // Echo of the submission while the user already typed more.
    assert_eq!(sync.observe("abc", "ab"), Remote::Unchanged);
    assert!(sync.needs_submit("abc"));
    assert_eq!(sync.observe("abc", "abc"), Remote::Converged);
    assert!(sync.synced("abc"));
}

#[test]
fn daw_edits_are_adopted_unless_both_sides_changed() {
    let mut sync = FileSync::new("note(60)");
    assert_eq!(sync.observe("note(60)", "note(62)"), Remote::Adopt);
    assert_eq!(sync.baseline, "note(62)");
    assert_eq!(
        sync.observe("note(62) // mine", "note(64)"),
        Remote::Conflict
    );
    sync.keep_local("note(64)");
    assert!(sync.needs_submit("note(62) // mine"));
}

#[test]
fn rejected_submissions_are_retried() {
    let mut sync = FileSync::new("a");
    sync.submit("ab");
    sync.rejected();
    assert!(sync.needs_submit("ab"));
    assert!(!sync.needs_submit("a"));
}
