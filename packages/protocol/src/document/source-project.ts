import { z } from "zod";
import { isValidVersionRange } from "../base/semver.js";
import { oxpTargetIdSchema, sha256HexSchema } from "../plugins/oxp.js";
import { pluginIdSchema } from "../plugins/plugin.js";

export const SOURCE_PROJECT_FORMAT_VERSION = 1 as const;

export const oxitoneVersionRangeSchema = z
  .string()
  .min(1)
  .max(128)
  .refine(isValidVersionRange, "oxitone version constraint must be a valid SemVer range");

const relativePathSchema = z
  .string()
  .min(1)
  .max(4096)
  .refine(
    (value) => !value.includes("\0") && !value.startsWith("/") && !value.startsWith("\\") && !/^[A-Za-z]:/.test(value),
    "project manifest paths must be relative to the project root",
  )
  .refine(
    (value) => !value.split(/[\\/]/).some((segment) => segment === ".."),
    "project manifest paths cannot traverse above the project root",
  );

export const projectPluginTargetLockSchema = z
  .object({
    sha256: sha256HexSchema,
  })
  .strict();
export type ProjectPluginTargetLock = z.infer<typeof projectPluginTargetLockSchema>;

/** Declarative OXP plugin dependency declared in `oxitone.json` (project or global scope). */
export const projectPluginDependencySchema = z
  .object({
    version: z.string().min(1).max(128),
    scope: z.enum(["auto", "project", "global"]).optional(),
    path: relativePathSchema.optional(),
    sha256: sha256HexSchema.optional(),
    targets: z.partialRecord(oxpTargetIdSchema, projectPluginTargetLockSchema).optional(),
  })
  .strict();
export type ProjectPluginDependency = z.infer<typeof projectPluginDependencySchema>;

/** One plugin may be declared at several versions, so finished parts keep the build they were made with. */
export const projectPluginDeclarationSchema = z.union([
  projectPluginDependencySchema,
  z.array(projectPluginDependencySchema).min(1).max(32),
]);
export type ProjectPluginDeclaration = z.infer<typeof projectPluginDeclarationSchema>;

/** Project-level plugin resolution & policy manifest inside `oxitone.json`. */
export const projectPluginsConfigSchema = z
  .object({
    policy: z.enum(["signed-only", "any"]).optional(),
    loadBuiltins: z.boolean().optional(),
    resolveGlobal: z.boolean().optional(),
    directories: z.array(relativePathSchema).max(32).optional(),
    dependencies: z.record(pluginIdSchema, projectPluginDeclarationSchema).optional(),
  })
  .strict();
export type ProjectPluginsConfig = z.infer<typeof projectPluginsConfigSchema>;

/** Source-backed Oxitone project manifest (`oxitone.json`) stored at the project root. */
export const sourceProjectConfigSchema = z
  .object({
    formatVersion: z.literal(SOURCE_PROJECT_FORMAT_VERSION),
    oxitone: oxitoneVersionRangeSchema.optional(),
    entry: relativePathSchema,
    sourceRoots: z.array(relativePathSchema).min(1).max(64).optional(),
    exclude: z.array(relativePathSchema).max(256).optional(),
    plugins: projectPluginsConfigSchema.optional(),
  })
  .strict();

export type SourceProjectConfig = z.infer<typeof sourceProjectConfigSchema>;
