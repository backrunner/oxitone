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
#[path = "../../../tests/unit/document/code/sync.rs"]
mod tests;
