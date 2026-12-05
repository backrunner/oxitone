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
    pub(crate) fn matches(&self, category: usize, query: &str) -> bool {
        let category_match = match category {
            1 => self.kind == "instrument",
            2 => self.kind == "effect",
            3 => self.kind == "visualizer",
            _ => true,
        };
        category_match
            && format!(
                "{} {} {} {}",
                self.display_name,
                self.vendor,
                self.plugin_id,
                self.package_name.as_deref().unwrap_or("")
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
mod tests {
    use super::parse_package_spec;

    #[test]
    fn parses_scoped_and_unscoped_package_specs() {
        assert_eq!(parse_package_spec("synth"), Some(("synth".into(), None)));
        assert_eq!(
            parse_package_spec("synth@1.2.3"),
            Some(("synth".into(), Some("1.2.3".into())))
        );
        assert_eq!(
            parse_package_spec("@acme/synth@2.0.0"),
            Some(("@acme/synth".into(), Some("2.0.0".into())))
        );
        assert_eq!(
            parse_package_spec("@acme/synth"),
            Some(("@acme/synth".into(), None))
        );
        assert_eq!(parse_package_spec("@acme/synth@"), None);
        for invalid in [
            "",
            "@acme",
            "@acme/a/b",
            "two packages",
            "../file",
            "--force",
            "synth@v 2",
            "synth@@latest",
        ] {
            assert_eq!(parse_package_spec(invalid), None);
        }
    }
}
