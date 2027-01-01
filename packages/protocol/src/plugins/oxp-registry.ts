import { z } from "zod";
import { pluginHostFields, pluginVersionSchema, validHostInterval } from "./host-version.js";
import { oxpTargetIdSchema, sha256HexSchema } from "./oxp.js";
import { pluginIdSchema } from "./plugin.js";

/** One solid OXP1 artifact. The file is a sibling of the index, never a URL. */
export const oxpReleaseSchema = z
  .strictObject({
    pluginId: pluginIdSchema,
    pluginVersion: pluginVersionSchema,
    vendor: z.string().trim().min(1).max(256),
    kind: z.enum(["instrument", "effect"]),
    abiMajor: z.literal(1),
    abiMinor: z.number().int().nonnegative(),
    ...pluginHostFields,
    file: z
      .string()
      .max(255)
      .regex(/^[a-zA-Z0-9][a-zA-Z0-9._+@-]*\.oxp$/),
    oxpSha256: sha256HexSchema,
    targets: z.partialRecord(oxpTargetIdSchema, sha256HexSchema).refine((map) => Object.keys(map).length > 0),
  })
  .refine(validHostInterval, "invalid registry host interval");
export type OxpRelease = z.infer<typeof oxpReleaseSchema>;

/** The reviewed npm catalog has one owner per scoped name. Local registries need no npm policy. */
const publisherSchema = z.strictObject({
  pluginId: pluginIdSchema.regex(/^[a-z0-9][a-z0-9-]*\.[a-z0-9][a-z0-9-]*$/),
  tier: z.enum(["official", "verified"]),
  autoUpdate: z.boolean(),
  blocked: z.boolean(),
});
const withdrawalsSchema = z
  .array(z.strictObject({ pluginId: pluginIdSchema, pluginVersion: pluginVersionSchema, oxpSha256: sha256HexSchema }))
  .max(4096);
export const oxpProductIdSchema = z
  .string()
  .max(64)
  .regex(/^[a-z0-9][a-z0-9_-]*$/);

/** Public product policy only. License IDs, credentials and account data never belong in signed metadata. */
export const oxpRegistryAccessSchema = z
  .strictObject({
    productId: oxpProductIdSchema,
    tokenRequired: z.boolean(),
    licenseIdRequired: z.boolean(),
    revoked: withdrawalsSchema.optional(),
  })
  .refine((policy) => policy.tokenRequired || policy.licenseIdRequired, "Private access requires authentication");
export type OxpRegistryAccess = z.infer<typeof oxpRegistryAccessSchema>;

const catalogSchema = z.strictObject({
  publishers: z.array(publisherSchema).max(4096),
  blockedScopes: z
    .array(
      z
        .string()
        .max(129)
        .regex(/^@[a-z0-9][a-z0-9-]*$/),
    )
    .max(4096)
    .optional(),
  revoked: withdrawalsSchema,
});
export type OxpCatalogPolicy = z.infer<typeof catalogSchema>;

export const oxpRegistrySchema = z
  .strictObject({
    formatVersion: z.literal(1),
    releases: z.array(oxpReleaseSchema).max(4096),
    catalog: catalogSchema.optional(),
    access: oxpRegistryAccessSchema.optional(),
  })
  .superRefine(({ releases, catalog, access }, ctx) => {
    const approved = new Set<string>();
    const revoked = new Set<string>();
    const hashes = new Set<string>();
    if (access && catalog)
      ctx.addIssue({ code: "custom", message: "An OXP index cannot mix private and npm policies" });
    if (catalog) {
      for (const p of catalog.publishers) {
        if (approved.has(p.pluginId) || (p.tier === "official") !== p.pluginId.startsWith("oxitone.")) {
          ctx.addIssue({ code: "custom", message: "Duplicate or invalid OXP publisher" });
        }
        approved.add(p.pluginId);
      }
      const blockedScopes = new Set(catalog.blockedScopes);
      for (const p of catalog.publishers)
        if (p.blocked || blockedScopes.has("@" + p.pluginId.split(".")[0])) approved.delete(p.pluginId);
    }
    for (const r of catalog?.revoked ?? access?.revoked ?? []) {
      revoked.add(r.pluginId + "@" + r.pluginVersion);
      hashes.add(r.oxpSha256);
    }
    const seen = new Set<string>();
    for (const release of releases) {
      if (
        (catalog && !approved.has(release.pluginId)) ||
        (access && release.pluginId.startsWith("oxitone.")) ||
        revoked.has(release.pluginId + "@" + release.pluginVersion) ||
        hashes.has(release.oxpSha256)
      ) {
        ctx.addIssue({ code: "custom", message: "Unapproved or revoked OXP release" });
      }
      if (catalog) {
        const key = release.pluginId + "@" + release.pluginVersion;
        if (seen.has(key) || release.pluginVersion.includes("+"))
          ctx.addIssue({ code: "custom", message: "Expected an immutable npm release" });
        seen.add(key);
      }
      for (const target of Object.keys(release.targets)) {
        const key = `${release.pluginId}@${release.pluginVersion.split("+")[0]}/${target}`;
        if (seen.has(key)) ctx.addIssue({ code: "custom", message: `ambiguous OXP release ${key}` });
        seen.add(key);
      }
    }
  });
export type OxpRegistry = z.infer<typeof oxpRegistrySchema>;

export const oxpUpdateStatusSchema = z.enum([
  "unlisted",
  "revoked",
  "unverified",
  "manual",
  "identity-mismatch",
  "digest-mismatch",
  "current",
  "incompatible",
  "outside-range",
  "locked",
  "development",
  "system",
  "available",
  "installed",
]);
export type OxpUpdateStatus = z.infer<typeof oxpUpdateStatusSchema>;

/** Small presentation payload. The registry URL, hashes and file paths stay in the updater. */
export const oxpCatalogUpdateSchema = z.strictObject({
  status: oxpUpdateStatusSchema.or(z.literal("failed")),
  version: pluginVersionSchema.optional(),
  cached: z.boolean(),
});
