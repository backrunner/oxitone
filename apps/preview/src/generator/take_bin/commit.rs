//! Resolve the selected take against the current document at click time.
//! An open bin must never retain copies of the note or stem buffers.
use super::{items, DocumentOperation, GeneratorArtifact, GeneratorCommand, Preview};

impl Preview {
    pub(super) fn commit_generator_artifact(&mut self, id: &str) {
        let Some(artifact) = items(self).iter().find(|item| match item {
            GeneratorArtifact::AudioTake { id: key, .. }
            | GeneratorArtifact::AudioStems { id: key, .. }
            | GeneratorArtifact::Pattern { id: key, .. } => id == key,
        }) else {
            return;
        };
        let (start_beat, duration_beats, track, mute_source_clip) = match artifact {
            GeneratorArtifact::AudioTake {
                start_beat,
                duration_beats,
                track,
                ..
            }
            | GeneratorArtifact::Pattern {
                start_beat,
                duration_beats,
                track,
                ..
            } => (
                *start_beat,
                *duration_beats,
                track.or_else(|| self.effective_target_track()),
                None,
            ),
            GeneratorArtifact::AudioStems {
                start_beat,
                duration_beats,
                source_clip,
                ..
            } => (
                *start_beat,
                *duration_beats,
                None,
                source_clip
                    .as_ref()
                    .map(|_| self.document.generators.mute_source_clip),
            ),
        };
        self.document_request(DocumentOperation::Generator {
            command: GeneratorCommand::Commit {
                artifact_id: id.to_owned(),
                track,
                start_beat,
                duration_beats: Some(duration_beats),
                fit_mode: self.document.generators.fit_mode.clone(),
                mute_source_clip,
            },
        });
    }
}
