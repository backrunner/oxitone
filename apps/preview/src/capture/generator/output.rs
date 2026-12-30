//! Disposable view-only data. Empty paths, no staged audio, no provider.
use crate::{
    app::preview::Preview,
    generator::wire::{GeneratorArtifact, GeneratorClipRef, GeneratorJobView, GeneratorStemFile},
};

pub(super) const COUNT: usize = 256;

pub(super) fn seed_jobs(s: &mut Preview) {
    let doc = s.document.view.as_mut().unwrap();
    doc.generator_jobs = (0..64)
        .map(|i| GeneratorJobView {
            id: format!("job-{i}"),
            generator: doc.generators[0].handle.clone(),
            generator_name: "ACE Music".into(),
            action_id: "generate_music".into(),
            action_kind: "generateAudio".into(),
            status: if i == 0 { "running" } else { "completed" }.into(),
            progress: Some(if i == 0 { "Rendering" } else { "Ready" }.into()),
            track: None,
            start_beat: (i % 4 * 16) as f64,
            duration_beats: 16.,
            error: None,
        })
        .collect();
}

pub(super) fn verify(s: &Preview, mode: &str) {
    let doc = s.document.view.as_ref().unwrap();
    assert_eq!(
        doc.generator_takes.len(),
        if mode == "takes" { COUNT } else { 0 }
    );
    assert_eq!(
        doc.generator_jobs.len(),
        if mode == "jobs" { 64 } else { 0 }
    );
}

pub(super) fn seed(s: &mut Preview) {
    let doc = s.document.view.as_mut().unwrap();
    assert!(doc.generator_takes.is_empty());
    doc.generator_takes = (0..COUNT)
        .map(|i| GeneratorArtifact::AudioStems {
            id: format!("fixture-{i}"),
            job_id: "test".into(),
            generator_name: "ACE Music".into(),
            label: format!("Take {:03}", i + 1),
            stems: ["Vocal", "Drums", "Bass", "Other"]
                .into_iter()
                .map(|name| GeneratorStemFile {
                    name: name.into(),
                    path: String::new(),
                })
                .collect(),
            start_beat: 0.,
            duration_beats: 16.,
            source_clip: Some(GeneratorClipRef { sample: 0, clip: 0 }),
        })
        .collect();
}

pub(super) fn drag_to_end(s: &Preview, w: &gpui::Window, cx: &gpui::App) {
    use gpui::{point, px};
    let b = s
        .document
        .generators
        .take_scroll
        .0
        .borrow()
        .base_handle
        .bounds();
    let x = b.right() - px(5.);
    super::pointer(w, point(x, b.top() + px(8.)), 0, cx);
    super::pointer(w, point(x, b.bottom() - px(1.)), 1, cx);
    super::pointer(w, point(x, b.bottom() - px(1.)), 2, cx);
}

pub(super) fn visible(s: &Preview, index: usize) {
    let ui = &s.document.generators;
    let markers = ui.areas.as_ref().unwrap().borrow();
    let count = markers.keys().filter(|id| id.starts_with("take:")).count();
    assert!((1..=8).contains(&count), "painted {count} takes");
    let target = markers[&format!("take:fixture-{index}")];
    let footer = markers["takes"];
    assert!(
        target.center().y < footer.top()
            && target.center().y > s.document.windows.desktop.get().top()
    );
    eprintln!(
        "Take Bin · {count}/{COUNT} visible · includes {}",
        index + 1
    );
}
