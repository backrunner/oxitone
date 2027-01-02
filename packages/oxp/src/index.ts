export {
  Compression,
  ENTRY_FLAG_EXECUTABLE,
  FOOTER_SIZE,
  HEADER_FLAG_ALIGNED_4K,
  HEADER_SIZE,
  OXP1_FOOTER_MAGIC,
  OXP1_MAGIC,
  OXP_FORMAT_MAJOR,
  OXP_FORMAT_MINOR,
  PAGE_ALIGNMENT,
  SectionKind,
  crc32,
  currentHostTargets,
  currentTargetId,
  defaultBinaryFilename,
  defaultBinaryFormat,
  isValidTargetId,
  selectOxpTarget,
  sha256Bytes,
  sha256Hex,
  validateEntryPath,
  type CompressionValue,
  type OxpPackageEntry,
  type OxpTocEntry,
  type SectionKindValue,
  type SolidWriteOptions,
} from "./format.js";
export { openSolidOxp, readSolidManifestFast, writeSolidOxp, type SolidOxpHandle } from "./solid.js";
export { openBundleOxp, readBundleManifestFast, writeBundleOxp, type BundleOxpHandle } from "./bundle.js";
export {
  inspectOxp,
  listOxpEntries,
  listOxpPresets,
  openOxp,
  readOxpDeclarativeUi,
  readOxpManifestFast,
  readOxpPreset,
  readOxpResource,
  readOxpTypes,
  verifyOxp,
  type OxpInspection,
  type OxpPackageHandle,
} from "./package.js";
export { convertOxp, type ConvertOxpOptions } from "./convert.js";
export { loadProjectOxpManifest } from "./project-manifest.js";
export {
  oxpPackConfigSchema,
  packOxpFromConfig,
  resolveProjectOxp,
  type OxpPackConfig,
  type PackFromConfigOverrides,
  type ResolvedProjectOxp,
} from "./project.js";
export {
  packOxp,
  type PackOxpOptions,
  type PackOxpResult,
  type PackPresetInput,
  type PackResourceInput,
  type PackTargetInput,
} from "./pack.js";
export { generatePluginDts, generateProjectPluginsDts } from "./typegen.js";
export {
  compareInstalledOxp,
  compareOxpRegistry,
  createOxpRegistry,
  releaseFromPackage,
  automaticOxpAllowed,
  revokedOxp,
  parseOxpRegistry,
  type OxpUpdate,
  type OxpUpdateStatus,
} from "./registry.js";
export { writePrivateOxpRegistry, type PrivateOxpRegistryOptions } from "./private-registry.js";
export { writeOxpRegistry } from "./registry-publish.js";
export type { OxpCredentialProvider, OxpRegistryAuth, OxpRegistryCredentials } from "./registry-auth.js";
export { normalizeRegistrySource, readOxpRegistry, type OxpRegistrySource } from "./registry-source.js";
export {
  createOxpUpdateSession,
  manageOxpUpdates,
  fetchOxpRelease,
  type OxpManagementOptions,
  type OxpManagementReport,
  type OxpPluginReport,
} from "./updates.js";
export {
  checkOxpHost,
  OXP_HOST_VERSION,
  scanOxpPlugins,
  selectDiscoveredOxp,
  discoverAllOxpPlugins,
  discoverOxpPluginsInDir,
  resolveGlobalPluginDirs,
  resolveProjectPluginDirs,
  type OxpInventory,
  type OxpDiscoveryIssue,
  type DiscoveredOxp,
  type OxpOrigin,
} from "./discovery.js";
export {
  matchesVersionRange,
  resolveOxpDependency,
  resolveProjectOxpDependencies,
  type ResolvedOxpDependency,
} from "./resolver.js";
export {
  declaredDependencies,
  dependencyFor,
  isPinned,
  pluginReferences,
  withDependency,
  type PluginReference,
} from "./dependencies.js";
export { oxpPackageName, parseOxpPackageSpec } from "./npm/profile.js";
export { packOxpNpm, publishOxpNpm, type OxpPublishOptions, type OxpPublishMode } from "./npm/publish.js";
export { downloadOxpNpm } from "./npm/download.js";
export { verifyOxpTarball } from "./npm/archive.js";
