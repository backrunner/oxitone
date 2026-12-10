import { z } from "zod";
import { pluginManifestSchema } from "./plugin.js";

export const OXP_MANIFEST_VERSION = 1 as const;

export const sha256HexSchema = z.string().regex(/^[a-f0-9]{64}$/);

export const oxpPackageFormatSchema = z.enum(["solid", "bundle"]);
export type OxpPackageFormat = z.infer<typeof oxpPackageFormatSchema>;

export const oxpTargetIdSchema = z.enum([
  "darwin-universal",
  "darwin-arm64",
  "darwin-x86_64",
  "windows-x86_64",
  "windows-arm64",
  "linux-x86_64-gnu",
  "linux-arm64-gnu",
  "linux-x86_64-musl",
  "linux-arm64-musl",
  "wasm32-oxp",
]);
export type OxpTargetId = z.infer<typeof oxpTargetIdSchema>;

const utf8Encoder = new TextEncoder();

const semverStringSchema = z
  .string()
  .min(5)
  .max(128)
  .regex(
    /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*)?(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$/,
    "must be a valid SemVer 2.0.0 version string",
  );

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i++) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

const safePackageRelativePath = z
  .string()
  .min(1)
  .max(512)
  .refine(
    (value) =>
      utf8Encoder.encode(value).length <= 512 &&
      !hasControlChar(value) &&
      !value.startsWith("/") &&
      !value.endsWith("/") &&
      !value.includes("\\") &&
      !value.includes(":") &&
      !value.split("/").some((seg) => seg === "" || seg === "." || seg === ".."),
    "OXP entry paths must be normalized relative POSIX paths",
  );

export const oxpTargetArtifactSchema = z
  .object({
    entry: safePackageRelativePath,
    sha256: sha256HexSchema,
    format: z.enum(["cdylib", "wasm"]),
    symbol: z.string().min(1).max(128).optional(),
  })
  .strict();
export type OxpTargetArtifact = z.infer<typeof oxpTargetArtifactSchema>;

export const oxpAssetRefSchema = z
  .object({
    entry: safePackageRelativePath,
    sha256: sha256HexSchema,
  })
  .strict();
export type OxpAssetRef = z.infer<typeof oxpAssetRefSchema>;

export const oxpUiSpecSchema = z
  .object({
    declarative: oxpAssetRefSchema.optional(),
    native: z.partialRecord(oxpTargetIdSchema, oxpAssetRefSchema).optional(),
  })
  .strict();
export type OxpUiSpec = z.infer<typeof oxpUiSpecSchema>;

export const oxpPresetEntrySchema = z
  .object({
    id: z.string().min(1).max(128),
    name: z.string().min(1).max(256),
    entry: safePackageRelativePath,
    sha256: sha256HexSchema,
  })
  .strict();
export type OxpPresetEntry = z.infer<typeof oxpPresetEntrySchema>;

export const oxpPluginSpecSchema = pluginManifestSchema
  .extend({
    pluginVersion: semverStringSchema,
    minHostVersion: semverStringSchema,
    displayName: z.string().trim().min(1).max(256),
    vendor: z.string().trim().min(1).max(256),
    license: z.string().max(256).optional(),
    description: z.string().max(1024).optional(),
    category: z.string().max(128).optional(),
  })
  .strict();
export type OxpPluginSpec = z.infer<typeof oxpPluginSpecSchema>;

/** Root `oxp.json` manifest: one standalone plugin per `.oxp` (solid binary or bundle dir). */
export const oxpManifestSchema = z
  .object({
    oxpVersion: z.literal(OXP_MANIFEST_VERSION),
    plugin: oxpPluginSpecSchema,
    targets: z
      .partialRecord(oxpTargetIdSchema, oxpTargetArtifactSchema)
      .refine((value) => Object.keys(value).length > 0 && Object.keys(value).length <= 32, {
        message: "oxp manifest must declare between 1 and 32 targets",
      }),
    ui: oxpUiSpecSchema.optional(),
    types: oxpAssetRefSchema.optional(),
    presets: z.array(oxpPresetEntrySchema).max(256).optional(),
    deterministic: z.enum(["bitwise", "bounded", "non-deterministic"]).optional(),
  })
  .strict();
export type OxpManifest = z.infer<typeof oxpManifestSchema>;

export const registerOxpOptionsSchema = z
  .object({
    path: z.string().min(1),
    expectedOxpHash: z
      .string()
      .regex(/^[a-fA-F0-9]{64}$/)
      .optional(),
    expectedBinaryHash: z
      .string()
      .regex(/^[a-fA-F0-9]{64}$/)
      .optional(),
    target: oxpTargetIdSchema.optional(),
  })
  .strict();
export type RegisterOxpOptions = z.infer<typeof registerOxpOptionsSchema>;

export const registeredOxpSchema = z.object({
  pluginId: z.string(),
  pluginVersion: z.string(),
  displayName: z.string(),
  vendor: z.string(),
  format: oxpPackageFormatSchema,
  target: oxpTargetIdSchema,
  oxpSha256: sha256HexSchema,
  binarySha256: sha256HexSchema,
  resolvedLibraryPath: z.string(),
});
export type RegisteredOxp = z.infer<typeof registeredOxpSchema>;

/** Declarative pack configuration (`oxp-pack.json`) for repeatable `.oxp` builds. */
export const oxpPackConfigSchema = z
  .object({
    manifest: z.string().min(1),
    out: z.string().min(1).optional(),
    format: oxpPackageFormatSchema.optional(),
    compression: z.enum(["deflate", "store"]).optional(),
    align4k: z.boolean().optional(),
    displayName: z.string().trim().min(1).max(256).optional(),
    vendor: z.string().trim().min(1).max(256).optional(),
    category: z.string().max(128).optional(),
    description: z.string().max(1024).optional(),
    license: z.string().max(256).optional(),
    deterministic: z.enum(["bitwise", "bounded", "non-deterministic"]).optional(),
    types: z.union([z.boolean(), z.string().min(1)]).optional(),
    ui: z.string().min(1).optional(),
    targets: z.partialRecord(oxpTargetIdSchema, z.string().min(1)).refine((v) => Object.keys(v).length > 0, {
      message: "oxp-pack config must declare at least one target",
    }),
    presets: z
      .array(
        z
          .object({
            id: z.string().min(1).max(128),
            name: z.string().min(1).max(256),
            path: z.string().min(1),
          })
          .strict(),
      )
      .optional(),
    resources: z.record(safePackageRelativePath, z.string().min(1)).optional(),
  })
  .strict();
export type OxpPackConfig = z.infer<typeof oxpPackConfigSchema>;
