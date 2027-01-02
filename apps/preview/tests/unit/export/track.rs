use super::{ExportTrack, ExportUi};
use oxitone_core::wire::{AudioExportFormat, TrackTap};
use oxitone_render::{OutputPolicy, StemMode};
use std::path::Path;

fn choose(name: &str) -> ExportUi {
    let mut ui = ExportUi::default();
    ui.track = Some(ExportTrack {
        id: "trk_bass".into(),
        name: name.into(),
    });
    ui
}

#[test]
fn one_track_is_one_file_even_after_a_stem_export() {
    let mut ui = choose("Bass");
    ui.stems = StemMode::Tracks;
    ui.include_metronome = true;
    ui.output_path = "/Music/夜航.02-Bass.wav".into();
    let options = ui.to_render_options();
    assert_eq!(options.stems, StemMode::None);
    assert!(!options.include_metronome);
    let track = options.track.unwrap();
    assert_eq!(track.id, "trk_bass");
    assert_eq!(track.tap, Some(TrackTap::MixerInput));
    assert_eq!(options.if_exists, OutputPolicy::Number);

    ui.set_format(AudioExportFormat::Flac);
    assert_eq!(ui.output_path, "/Music/夜航.02-Bass.flac");
    ui.tap = TrackTap::Master;
    ui.replace_target = Some(ui.output_path.clone().into());
    let options = ui.to_render_options();
    assert_eq!(options.track.unwrap().tap, Some(TrackTap::Master));
    assert_eq!(options.if_exists, OutputPolicy::Replace);

    // The project export keeps its own choices.
    ui.track = None;
    let options = ui.to_render_options();
    assert_eq!(options.stems, StemMode::Tracks);
    assert!(options.track.is_none() && options.include_metronome);
}

#[test]
fn the_default_name_adds_the_track_and_stays_in_its_folder() {
    let path = |name: &str| choose(name).track_path("/Music/夜航.02.wav".into());
    assert_eq!(path("Bass"), Path::new("/Music/夜航.02-Bass.wav"));
    assert_eq!(path("鼓 1.5"), Path::new("/Music/夜航.02-鼓 1.5.wav"));
    assert_eq!(path("../kick/A"), Path::new("/Music/夜航.02-.._kick_A.wav"));
    let song = ExportUi::default().track_path("/Music/song.wav".into());
    assert_eq!(song, Path::new("/Music/song.wav"));
}
