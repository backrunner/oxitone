import { z } from "zod";

export const SOURCE_PROJECT_FORMAT_VERSION = 1 as const;

const relativePathSchema = z
  .string()
  .min(1)
  .max(4096)
  .refine(
    (value) => !value.includes("\0") && !value.startsWith("/") && !/^[A-Za-z]:[\\/]/.test(value),
    "project manifest paths must be relative to the project root",
  )
  .refine(
    (value) => !value.split(/[\\/]/).some((segment) => segment === ".."),
    "project manifest paths cannot traverse above the project root",
  );

/** Source-backed Oxitone project manifest (`oxitone.json`) stored at the project root. */
export const sourceProjectConfigSchema = z
  .object({
    formatVersion: z.literal(SOURCE_PROJECT_FORMAT_VERSION),
    entry: relativePathSchema,
    sourceRoots: z.array(relativePathSchema).min(1).max(64).optional(),
    exclude: z.array(relativePathSchema).max(256).optional(),
  })
  .strict();

export type SourceProjectConfig = z.infer<typeof sourceProjectConfigSchema>;
