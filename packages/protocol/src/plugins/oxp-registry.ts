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

export const oxpRegistrySchema = z
  .strictObject({
    formatVersion: z.literal(1),
    releases: z.array(oxpReleaseSchema).max(4096),
  })
  .superRefine(({ releases }, ctx) => {
    const seen = new Set<string>();
    for (const release of releases) {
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
