//! Mix one Playlist track down to a file, so its instruments and inserts can be switched off.
use super::{controls::field_label, destination::safe_name, state::ExportUi};
use crate::{
    app::preview::Preview,
    engine::model::ViewProject,
    playlist::header_action,
    ui::{icons::Icon, theme::Theme, tokens::font},
};
use gpui::{prelude::*, *};
use oxitone_core::wire::{TrackMixdown, TrackSpec, TrackTap};
use oxitone_render::StemMode;
use std::path::PathBuf;

/// The Track chosen from its Playlist header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportTrack {
    pub id: String,
    pub name: String,
}

pub(crate) fn display_name(track: &TrackSpec, index: usize) -> String {
    track
        .name
        .clone()
        .unwrap_or_else(|| format!("Track {}", index + 1))
}

impl ExportUi {
    /// Everything except a stem directory, whatever the last project export used.
    pub(super) fn single_file(&self) -> bool {
        self.track.is_some() || self.stems == StemMode::None
    }

    pub(super) fn mixdown(&self) -> Option<TrackMixdown> {
        let track = self.track.as_ref()?;
        Some(TrackMixdown {
            id: track.id.clone(),
            tap: Some(self.tap),
        })
    }

    /// The accepted edit may have renamed the Track since its button was clicked.
    pub(super) fn refresh_track(&mut self, project: &ViewProject) {
        let Some(chosen) = &mut self.track else {
            return;
        };
        let tracks = &project.snapshot.tracks;
        if let Some(index) = tracks.iter().position(|track| track.id == chosen.id) {
            chosen.name = display_name(&tracks[index], index);
        }
    }

    /// `song.wav` becomes `song-Bass.wav`.
    pub(super) fn track_path(&self, song: PathBuf) -> PathBuf {
        let Some(track) = &self.track else {
            return song;
        };
        let part = |value: Option<&std::ffi::OsStr>| {
            value.unwrap_or_default().to_string_lossy().into_owned()
        };
        let (stem, extension) = (part(song.file_stem()), part(song.extension()));
        song.with_file_name(format!("{stem}-{}.{extension}", safe_name(&track.name)))
    }
}

pub(crate) fn header_button(
    this: &Preview,
    track: &TrackSpec,
    index: usize,
    cx: &Context<Preview>,
) -> impl IntoElement {
    let chosen = ExportTrack {
        id: track.id.clone(),
        name: display_name(track, index),
    };
    let key = format!("track-mixdown-{}", track.id);
    header_action::button(this, key, Icon::Output, "Mix down track to a file").on_click(
        cx.listener(move |this, _, window, cx| {
            this.workspace_focus.focus(window, cx);
            this.open_track_export(chosen.clone(), cx);
            cx.stop_propagation();
            cx.notify();
        }),
    )
}

/// Replaces the Master / Tracks / Mixer buses choice while one Track is being mixed down.
pub(super) fn rows(
    exp: &ExportUi,
    track: &ExportTrack,
    t: Theme,
    cx: &mut Context<Preview>,
) -> Div {
    let row = |label| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(field_label(t, label))
    };
    let mut taps = row("Signal");
    for (tap, label) in [
        (TrackTap::MixerInput, "Before mixer"),
        (TrackTap::Master, "Through master"),
    ] {
        taps = taps.child(
            t.tool(format!("export-tap-{label}"), label, exp.tap == tap)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.document.export.running {
                        this.document.export.tap = tap;
                        this.document.export.report = None;
                        cx.notify();
                    }
                })),
        );
    }
    let hint = match exp.tap {
        TrackTap::MixerInput => {
            "Includes channel effects, level and pan. Play it on the same bus, then turn the track off."
        }
        TrackTap::Master => "Includes buses, sends, master effects and the limiter.",
    };
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            row("Track").child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(font::BODY))
                    .text_color(rgb(t.text))
                    .child(track.name.clone()),
            ),
        )
        .child(taps)
        .child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(hint),
        )
}

#[cfg(test)]
#[path = "../../tests/unit/export/track.rs"]
mod tests;
