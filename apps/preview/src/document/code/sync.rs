//! Pure sync rules between the embedded editor buffer and the Document draft text.
//!
//! The editor never writes files: local text is submitted as a Document `code`
//! operation, and Document views carry the accepted draft back. A common baseline
//! tells local typing, DAW edits and conflicts apart (see 21-editor-session.md).
use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileSync {
    /// Text both the editor and the Document agree on.
    pub baseline: String,
    /// Text submitted as a `code` operation that no Document view has echoed yet.
    pub submitted: Option<String>,
}

/// How a newly observed Document text relates to the editor buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remote {
    /// Both sides hold the same text.
    Converged,
    /// Nothing for the editor to apply; pending local edits keep their turn.
    Unchanged,
    /// Only the Document changed: apply it to the editor.
    Adopt,
    /// Both sides changed since the baseline.
    Conflict,
}

impl FileSync {
    pub fn new(text: &str) -> Self {
        Self {
            baseline: text.into(),
            submitted: None,
        }
    }

    pub fn observe(&mut self, local: &str, remote: &str) -> Remote {
        if remote == local {
            self.baseline = remote.into();
            self.submitted = None;
            Remote::Converged
        } else if self.submitted.as_deref() == Some(remote) {
            // Our earlier submission was accepted while the user kept typing.
            self.baseline = remote.into();
            self.submitted = None;
            Remote::Unchanged
        } else if remote == self.baseline {
            Remote::Unchanged
        } else if local == self.baseline {
            self.baseline = remote.into();
            self.submitted = None;
            Remote::Adopt
        } else {
            Remote::Conflict
        }
    }

    pub fn needs_submit(&self, local: &str) -> bool {
        local != self.baseline && self.submitted.as_deref() != Some(local)
    }

    pub fn submit(&mut self, local: &str) {
        self.submitted = Some(local.into());
    }

    /// A rejected submission is retried with the next change or flush.
    pub fn rejected(&mut self) {
        self.submitted = None;
    }

    /// Keep the editor text over a conflicting remote: it becomes the next submission.
    pub fn keep_local(&mut self, remote: &str) {
        self.baseline = remote.into();
        self.submitted = None;
    }

    pub fn synced(&self, local: &str) -> bool {
        local == self.baseline && self.submitted.is_none()
    }
}

/// Smallest single replacement turning `old` into `new`, as a UTF-16 range of `old`
/// plus its replacement text. Boundaries fall on characters and never split CRLF.
pub fn minimal_edit(old: &str, new: &str) -> Option<(Range<usize>, String)> {
    if old == new {
        return None;
    }
    let mut prefix = 0;
    for ((index, a), b) in old.char_indices().zip(new.chars()) {
        if a != b {
            break;
        }
        prefix = index + a.len_utf8();
    }
    if prefix > 0 && old.as_bytes()[prefix - 1] == b'\r' {
        prefix -= 1;
    }
    let (old_rest, new_rest) = (&old[prefix..], &new[prefix..]);
    let mut suffix = 0;
    for (a, b) in old_rest.chars().rev().zip(new_rest.chars().rev()) {
        if a != b || suffix + a.len_utf8() > old_rest.len().min(new_rest.len()) {
            break;
        }
        suffix += a.len_utf8();
    }
    let old_end = old.len() - suffix;
    if suffix > 0
        && old_end > prefix
        && old.as_bytes()[old_end] == b'\n'
        && old.as_bytes()[old_end - 1] == b'\r'
    {
        suffix -= 1;
    }
    let start = old[..prefix].encode_utf16().count();
    let end = start + old[prefix..old.len() - suffix].encode_utf16().count();
    Some((start..end, new[prefix..new.len() - suffix].to_owned()))
}

#[cfg(test)]
mod tests {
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
    }
}
