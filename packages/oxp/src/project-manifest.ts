import { readFile, stat } from "node:fs/promises";
import { join, resolve } from "node:path";
import {
  ErrorCode,
  SOURCE_PROJECT_FORMAT_VERSION,
  sourceProjectConfigSchema,
  type SourceProjectConfig,
} from "@oxitone/protocol";
import { oxpError } from "./format.js";

/** Read and validate `<projectRoot>/oxitone.json`, returning `undefined` when absent. */
export async function loadProjectOxpManifest(projectRoot: string): Promise<SourceProjectConfig | undefined> {
  const manifestPath = join(resolve(projectRoot), "oxitone.json");
  let text: string;
  try {
    const info = await stat(manifestPath);
    if (!info.isFile()) return undefined;
    text = await readFile(manifestPath, "utf8");
  } catch (err) {
    if ((err as NodeJS.ErrnoException)?.code === "ENOENT") return undefined;
    throw err;
  }
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (err) {
    throw oxpError(
      `invalid JSON in ${manifestPath}: ${err instanceof Error ? err.message : String(err)}`,
      ErrorCode.InvalidProject,
    );
  }
  if (
    typeof raw === "object" &&
    raw !== null &&
    "formatVersion" in raw &&
    (raw as { formatVersion?: unknown }).formatVersion !== SOURCE_PROJECT_FORMAT_VERSION
  ) {
    throw oxpError(
      `unsupported oxitone.json formatVersion: ${String((raw as { formatVersion?: unknown }).formatVersion)}`,
      ErrorCode.ProtocolVersionUnsupported,
    );
  }
  const parsed = sourceProjectConfigSchema.safeParse(raw);
  if (!parsed.success) {
    const issue = parsed.error.issues[0];
    throw oxpError(
      `invalid oxitone.json${issue ? ` at ${issue.path.join(".") || "root"}: ${issue.message}` : ""}`,
      ErrorCode.InvalidProject,
    );
  }
  return parsed.data;
}
