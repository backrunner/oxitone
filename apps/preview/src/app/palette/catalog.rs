//! Palette entries built from the current project. Nothing is instantiated to list a plugin.
use super::search::score;
use crate::{
    app::preview::Preview,
    app::shortcuts::PlaybackShortcut,
    document::{project_edit::ProjectEdit, wire::DocumentOperation},
    plugin::{appearance::Device, details::DetailTarget, skin::identity},
    ui::icons::Icon,
    workspace::windows::navigation::View,
};
use gpui::*;

#[derive(Clone)]
pub(super) enum Run {
    Playback(PlaybackShortcut),
    Document(Box<DocumentOperation>),
    AfterCode(Box<DocumentOperation>),
    View(View),
    Save,
    Export,
    Shortcuts,
    FitArrangement,
    CreateChannel,
    CreateBus,
    /// Select the strip, then open one of its devices.
    Open(DetailTarget),
    Locate(u64),
}

#[derive(Clone)]
pub(super) enum Mark {
    Icon(Icon),
    Device(Device, Option<identity::Identity>),
}

#[derive(Clone)]
pub(super) struct Entry {
    pub mark: Mark,
    pub label: String,
    pub detail: String,
    pub keys: &'static str,
    pub run: Run,
}

/// Enough to browse; a longer list is better served by another letter.
const LIMIT: usize = 60;

pub(super) fn entries(this: &Preview) -> Vec<Entry> {
    let mut all = commands(this);
    all.extend(places(this));
    all.extend(plugins(this));
    let query = this.palette.query.trim();
    if query.is_empty() {
        all.truncate(LIMIT);
        return all;
    }
    let mut ranked: Vec<_> = all
        .into_iter()
        .filter_map(|entry| {
            // The name decides; context such as the channel can still complete a match.
            let name = score(query, &entry.label).map(|s| s + 12);
            let context = score(query, &format!("{} {}", entry.label, entry.detail));
            Some((name.max(context)?, entry))
        })
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    ranked.truncate(LIMIT);
    ranked.into_iter().map(|(_, entry)| entry).collect()
}

fn commands(this: &Preview) -> Vec<Entry> {
    use PlaybackShortcut::*;
    let mut list = Vec::new();
    let mut add = |icon, label: &str, keys, run| {
        list.push(Entry {
            mark: Mark::Icon(icon),
            label: label.into(),
            detail: "Command".into(),
            keys,
            run,
        });
    };
    if this.project.is_some() {
        let play = if this.is_playing() { "Pause" } else { "Play" };
        add(Icon::Play, play, "Space", Run::Playback(Toggle));
        add(
            Icon::Stop,
            "Stop and return to cue",
            "⇧Space",
            Run::Playback(Stop),
        );
        add(Icon::Loop, "Toggle loop", "L", Run::Playback(Loop));
        add(
            Icon::Left,
            "Go to project start",
            "⌘Home",
            Run::Playback(Start),
        );
        add(Icon::Fit, "Fit arrangement", "", Run::FitArrangement);
    }
    if this.document.view.is_some() {
        let project = |edit| Run::AfterCode(Box::new(DocumentOperation::Project { edit }));
        add(
            Icon::Plus,
            "Add track",
            "",
            project(ProjectEdit::CreateTrack {
                name: None,
                channels: None,
                tempo: None,
            }),
        );
        add(
            Icon::Plus,
            "Add pattern",
            "",
            project(ProjectEdit::CreatePattern {
                length_beats: 4.,
                place_on_new_track: None,
                name: None,
            }),
        );
        add(Icon::Plus, "Add mixer channel", "", Run::CreateChannel);
        add(Icon::Plus, "Add bus", "", Run::CreateBus);
        add(
            Icon::Undo,
            "Undo",
            "⌘Z",
            Run::AfterCode(Box::new(DocumentOperation::Undo)),
        );
        add(
            Icon::Undo,
            "Redo",
            "⇧⌘Z",
            Run::AfterCode(Box::new(DocumentOperation::Redo)),
        );
        add(Icon::Check, "Save", "⌘S", Run::Save);
    }
    if this.project.is_some() {
        add(Icon::Output, "Export audio", "⇧⌘R", Run::Export);
    }
    for view in this.view_options() {
        list.push(Entry {
            mark: Mark::Icon(view.icon()),
            label: view.label().into(),
            detail: "View".into(),
            keys: match view {
                View::Arrange => "F5",
                View::Source => "⌘E",
                _ => "",
            },
            run: Run::View(view),
        });
    }
    list.push(Entry {
        mark: Mark::Icon(Icon::Info),
        label: "Keyboard shortcuts".into(),
        detail: "Help".into(),
        keys: "?",
        run: Run::Shortcuts,
    });
    list
}

/// Instruments, inserts and markers of the open song.
fn places(this: &Preview) -> Vec<Entry> {
    let Some(project) = &this.project else {
        return Vec::new();
    };
    let mark = |id: &str, version: &str| {
        let builtin = project
            .plugins
            .get(&(id.to_owned(), version.to_owned()))
            .is_some_and(|info| info.library.is_none());
        let device = Device::for_plugin(id, version, builtin);
        let identity = (device != Device::External)
            .then(|| identity::identity(id))
            .flatten();
        Mark::Device(device, identity)
    };
    let mut list = Vec::new();
    let song = &project.snapshot;
    for channel in &song.channels {
        let owner = channel.name.clone().unwrap_or_else(|| "Channel".into());
        let instrument = &channel.instrument;
        let kind = crate::mixer::model::plugin_name(&instrument.plugin_id);
        list.push(Entry {
            mark: mark(&instrument.plugin_id, &instrument.plugin_version),
            label: owner.clone(),
            detail: format!("{kind} · Instrument"),
            keys: "",
            run: Run::Open(DetailTarget::Instrument(channel.id.clone())),
        });
        for (slot, effect) in channel.effect_chain.iter().enumerate() {
            list.push(Entry {
                mark: mark(&effect.plugin_id, &effect.plugin_version),
                label: crate::mixer::model::plugin_name(&effect.plugin_id),
                detail: format!("{owner} · Insert {}", slot + 1),
                keys: "",
                run: Run::Open(DetailTarget::ChannelInsert(channel.id.clone(), slot)),
            });
        }
    }
    for bus in &song.mixer_channels {
        let owner = bus.name.clone().unwrap_or_else(|| "Bus".into());
        for (slot, effect) in bus.inserts.iter().enumerate() {
            list.push(Entry {
                mark: mark(&effect.plugin_id, &effect.plugin_version),
                label: crate::mixer::model::plugin_name(&effect.plugin_id),
                detail: format!("{owner} · Insert {}", slot + 1),
                keys: "",
                run: Run::Open(DetailTarget::BusInsert(bus.id.clone(), slot)),
            });
        }
    }
    for marker in &song.markers {
        let beat = marker.start_beat.to_f64();
        list.push(Entry {
            mark: Mark::Icon(Icon::Right),
            label: marker
                .name
                .clone()
                .unwrap_or_else(|| format!("Marker at beat {}", beat + 1.)),
            detail: "Marker".into(),
            keys: "",
            run: Run::Locate(crate::transport::playback::frame(project, beat)),
        });
    }
    list
}

/// Effects can be added to the selected strip in one step.
fn plugins(this: &Preview) -> Vec<Entry> {
    let Some(view) = this
        .document
        .view
        .as_ref()
        .filter(|_| this.document_ready())
    else {
        return Vec::new();
    };
    let strips = this.ordered_strips();
    let Some(strip) = strips.iter().find(|s| s.id == this.selected_scope) else {
        return Vec::new();
    };
    let slot = strip.add_slot();
    view.plugins
        .iter()
        .filter(|entry| entry.kind != "instrument" && entry.availability == "available")
        .map(|entry| Entry {
            mark: Mark::Device(entry.device(), entry.identity()),
            label: format!("Add {}", entry.title()),
            detail: format!("{} · to {}", entry.family(), strip.name),
            keys: "",
            run: Run::Document(Box::new(DocumentOperation::AssignPlugin {
                plugin: entry.handle.clone(),
                owner: slot.owner.clone(),
                target: slot.target.clone(),
                instance: None,
            })),
        })
        .collect()
}

impl Preview {
    pub(super) fn run_palette(&mut self, run: Run, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace_focus.focus(window, cx);
        match run {
            Run::Playback(shortcut) => self.playback_shortcut(shortcut),
            Run::Document(operation) => self.document_request(*operation),
            Run::AfterCode(operation) => self.after_code(*operation, cx),
            Run::View(view) => self.open_view(view, window, cx),
            Run::Save => self.save_with_code(cx),
            Run::Export => self.open_export(cx),
            Run::Shortcuts => self.show_shortcuts = true,
            Run::FitArrangement => {
                self.workspace.playlist_fitted = false;
                self.workspace.arrangement.set_offset(point(px(0.), px(0.)));
            }
            Run::CreateChannel => self.create_channel(),
            Run::CreateBus => self.create_bus(),
            Run::Open(target) => {
                self.select_mixer(target.owner());
                self.open_plugin(target, cx);
            }
            Run::Locate(frame) => self.locate_frame(frame),
        }
        cx.notify();
    }
}
