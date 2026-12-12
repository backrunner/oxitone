import { z } from "zod";
import { projectSnapshotSchema } from "../engine/snapshot.js";
import { entityIdSchema } from "../base/primitives.js";
import { checkProjectFormatVersion, PROJECT_FORMAT_VERSION } from "../base/version.js";

export { PROJECT_FORMAT_VERSION };

export const projectFileSchema = projectSnapshotSchema
  .safeExtend({
    formatVersion: z.string().superRefine((value, context) => {
      try {
        checkProjectFormatVersion(value);
      } catch (error) {
        context.addIssue({ code: "custom", message: (error as Error).message });
      }
    }),
    projectId: entityIdSchema,
  })
  .refine((document) => document.projectId === document.id, {
    message: "projectId must equal snapshot id",
    path: ["projectId"],
  });
export type ProjectFile = z.infer<typeof projectFileSchema>;
