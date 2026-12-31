//! Static catalog projection. Selection and browsing do not instantiate a plugin.
use gpui::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Usage {
    #[serde(rename = "instanceId")]
    pub(crate) instance_id: Option<String>,
    pub(crate) kind: String,
    pub(crate) owner: String,
    pub(crate) index: usize,
    pub(crate) label: String,
}
impl Usage {
    pub(crate) fn target(&self) -> crate::plugin::details::DetailTarget {
        use crate::plugin::details::DetailTarget;
        match self.kind.as_str() {
            "instrument" => DetailTarget::Instrument(self.owner.clone()),
            "channelInsert" => DetailTarget::ChannelInsert(self.owner.clone(), self.index),
            _ => DetailTarget::BusInsert(self.owner.clone(), self.index),
        }
    }
    pub(crate) fn handle(&self) -> String {
        self.instance_id.clone().unwrap_or_else(|| {
            if self.kind == "instrument" {
                format!("{}:instrument", self.owner)
            } else {
                format!("{}:effect:{}", self.owner, self.index)
            }
        })
    }
}
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RegistryStatus {
    pub(crate) status: String,
    version: Option<String>,
    cached: bool,
}

impl RegistryStatus {
    pub(crate) fn label(&self) -> String {
        let text = match self.status.as_str() {
            "available" => "Update available",
            "installed" => "Installed",
            "current" => "Up to date",
            "locked" => "Project locked",
            "unlisted" => "Not listed",
            "incompatible" => "No compatible build",
            "outside-range" => "Outside version range",
            "revoked" => "Withdrawn by registry · review installation",
            "unverified" => "Build not verified by registry",
            "manual" => "Manual update only",
            "identity-mismatch" => "Publisher or plugin type differs",
            "digest-mismatch" => "Package digest differs",
            "development" => "Development build",
            "system" => "Externally managed",
            _ => "Update check failed",
        };
        let mut label = text.to_string();
        if let Some(version) = &self.version {
            label.push_str(" · ");
            label.push_str(version);
        }
        if self.cached {
            label.push_str(" (cached)");
        }
        label
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub(crate) handle: String,
    pub(crate) plugin_id: String,
    pub(crate) plugin_version: String,
    pub(crate) display_name: String,
    pub(crate) vendor: String,
    pub(crate) kind: String,
    pub(crate) source: String,
    pub(crate) package_name: Option<String>,
    pub(crate) package_version: Option<String>,
    pub(crate) license: Option<String>,
    pub(crate) availability: String,
    pub(crate) validation: String,
    pub(crate) diagnostic: Option<String>,
    pub(crate) library_path: Option<String>,
    pub(crate) oxp_path: Option<String>,
    pub(crate) oxp_format: Option<String>,
    pub(crate) host_range: Option<String>,
    pub(crate) registry_status: Option<RegistryStatus>,
    pub(crate) sha256: Option<String>,
    pub(crate) parameters: Vec<oxitone_core::wire::ParameterSpec>,
    pub(crate) vst3: Option<crate::vst3::model::Catalog>,
    pub(crate) usages: Vec<Usage>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibrarySection {
    Uses,
    Details,
    Vst3,
}
#[derive(Default)]
pub struct ManagerUi {
    pub vst3: crate::vst3::model::WorkbenchUi,
    pub assignment: Option<crate::plugin::picker::Slot>,
    pub assignment_pending: bool,
    pub details_scroll: ScrollHandle,
    pub open: bool,
    pub searching: bool,
    pub(crate) adding: bool,
    pub(crate) package_input: String,
    pub(crate) input_error: Option<String>,
    pub query: String,
    pub(crate) category: usize,
    pub(crate) selected: Option<String>,
    pub list_scroll: ScrollHandle,
    pub section: Option<LibrarySection>,
    pub select_all: bool,
    pub filter_bounds: std::rc::Rc<std::cell::Cell<[Bounds<Pixels>; 4]>>,
    /// Measured rows by handle, for pointer smokes that drag a plugin out of the list.
    pub rows: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
}
impl CatalogEntry {
    pub(crate) fn device(&self) -> crate::plugin::appearance::Device {
        crate::plugin::appearance::Device::for_plugin(
            &self.plugin_id,
            &self.plugin_version,
            self.source == "builtin",
        )
    }
    pub(crate) fn title(&self) -> String {
        if self.device() == crate::plugin::appearance::Device::External {
            self.display_name.clone()
        } else {
            crate::mixer::model::plugin_name(&self.plugin_id)
        }
    }
    pub(crate) fn family(&self) -> &'static str {
        use crate::plugin::appearance::Device::*;
        match self.device() {
            Wave | Partials | Noise => "Synthesis",
            Pads => "Drums",
            Sample => "Sampling",
            Tone => "Filter & EQ",
            Dynamics => "Dynamics",
            Drive | Tape => "Saturation",
            Delay | Space => "Delay & space",
            Motion if self.plugin_id.ends_with("-shifter") => "Pitch",
            Motion => "Modulation",
            Stereo => "Stereo",
            Monitor => "Visualizer",
            Utility => "Utility",
            External if self.source == "vst3" => "VST3 offline",
            External if self.kind == "instrument" => "Instrument",
            External if self.kind == "visualizer" => "Visualizer",
            External => "Effect",
        }
    }
    pub(crate) fn matches(&self, category: usize, query: &str) -> bool {
        let category_match = match category {
            1 => self.kind == "instrument",
            2 => self.kind == "effect",
            3 => self.kind == "visualizer",
            _ => true,
        };
        if !category_match || query.is_empty() {
            return category_match;
        }
        format!(
            "{} {} {} {} {} {} {} {} {}",
            self.title(),
            self.family(),
            self.kind,
            self.display_name,
            self.vendor,
            self.plugin_id,
            self.source,
            self.package_name.as_deref().unwrap_or(""),
            self.oxp_path.as_deref().unwrap_or(""),
        )
        .to_lowercase()
        .contains(&query.to_lowercase())
    }
}

pub(crate) fn parse_package_spec(input: &str) -> Option<(String, Option<String>)> {
    if input.is_empty() {
        return None;
    }
    let marker = if input.starts_with('@') {
        input[1..].find('@').map(|index| index + 1)
    } else {
        input.find('@')
    };
    let (name, version) = marker.map_or_else(
        || Some((input.to_owned(), None)),
        |index| {
            let (name, version) = input.split_at(index);
            (!name.is_empty() && version.len() > 1)
                .then(|| (name.to_owned(), Some(version[1..].to_owned())))
        },
    )?;
    let valid_component = |part: &str| {
        part.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    };
    let valid_name = if let Some(scoped) = name.strip_prefix('@') {
        scoped
            .split_once('/')
            .is_some_and(|(scope, package)| valid_component(scope) && valid_component(package))
    } else {
        valid_component(&name)
    };
    let valid_version = version.as_ref().is_none_or(|version| {
        version.len() <= 128
            && version
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric())
            && version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+~-".contains(&b))
    });
    (valid_name && name.len() <= 256 && valid_version).then_some((name, version))
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/library/manager_model.rs"]
mod tests;
