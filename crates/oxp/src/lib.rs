//! `oxitone-oxp` — OXP 1.0 custom binary container (`OXP1`), isomorphic directory
//! bundle format, Rust Packaging SDK, integrity verifier, and global/project resolver.

pub mod bundle;
pub mod cache;
pub mod convert;
pub mod format;
pub mod manifest;
pub mod pack;
pub mod package;
pub mod resolver;
pub mod solid;
pub mod targets;
pub mod typegen;

pub use bundle::{write_bundle, BundleArchive};
pub use cache::default_cache_dir;
pub use convert::{bundle_to_solid, convert_oxp, solid_to_bundle};
pub use format::{
    sha256_bytes, sha256_hex, validate_entry_path, validate_manifest, Compression, OxpFooter,
    OxpHeader, PackageEntry, SectionKind, SolidWriteOptions, TocEntry, OXP1_FOOTER_MAGIC,
    OXP1_MAGIC,
};
pub use pack::{OxpBuilder, OxpPackFormat, PackResult};
pub use package::{inspect_oxp, MaterializedTarget, OxpInspection, OxpPackage};
pub use resolver::{
    discover_in_dir, global_plugin_dirs, resolve_plugin, DiscoveredOxp, PluginOrigin, PluginScope,
};
pub use solid::{write_solid, SolidArchive};
pub use targets::{
    current_host_targets, current_target_id, default_binary_filename, default_binary_format,
    is_valid_target_id, select_target, target_library_extension, KNOWN_TARGETS,
};
pub use typegen::{generate_plugin_dts, generate_project_dts};
