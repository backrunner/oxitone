import { copyFile, lstat, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { ErrorCode, OxitoneError, sourceNoteSchema, type McpPollingSpec } from "@oxitone/protocol";
import type {
  GeneratorRunContext,
  GeneratorRunInput,
  GeneratorRunOutput,
  McpCallResult,
  McpClientTransport,
} from "./types.js";

const MAX_AUDIO_BYTES = 256 * 1024 * 1024;
const DEFAULT_COMPLETED = ["complete", "completed", "succeeded", "done"];
const DEFAULT_FAILED = ["failed", "error", "cancelled"];

function extractPayload(result: McpCallResult): Record<string, unknown> {
  if (result.isError) {
    const text = (result.content ?? [])
      .map((item) => (typeof item === "object" && item !== null && "text" in item ? String(item.text) : ""))
      .filter(Boolean)
      .join(" ");
    throw new OxitoneError(ErrorCode.PluginHostCrashed, text || "MCP tool returned an error");
  }
  if (typeof result.structuredContent === "object" && result.structuredContent !== null) {
    return result.structuredContent as Record<string, unknown>;
  }
  for (const item of result.content ?? []) {
    if (typeof item !== "object" || item === null) continue;
    const record = item as Record<string, unknown>;
    if (record.type === "text" && typeof record.text === "string") {
      try {
        const parsed = JSON.parse(record.text);
        if (typeof parsed === "object" && parsed !== null && !Array.isArray(parsed)) {
          return parsed as Record<string, unknown>;
        }
      } catch {
        /* Try next content item or inspect binary blocks below. */
      }
    }
  }
  return {};
}

async function sleep(ms: number, signal: AbortSignal): Promise<void> {
  if (signal.aborted) throw new OxitoneError(ErrorCode.PluginHostTimeout, "MCP task cancelled");
  await new Promise<void>((resolve, reject) => {
    const timer = setTimeout(() => {
      signal.removeEventListener("abort", onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(timer);
      reject(new OxitoneError(ErrorCode.PluginHostTimeout, "MCP task cancelled"));
    };
    signal.addEventListener("abort", onAbort, { once: true });
  });
}

/** Poll an async status tool when an MCP call returns a pending task handle. */
export async function resolveMcpResultWithPolling(
  transport: McpClientTransport,
  initial: McpCallResult,
  polling: McpPollingSpec | undefined,
  context: GeneratorRunContext,
): Promise<McpCallResult> {
  if (!polling) return initial;
  let current = initial;
  let payload = extractPayload(current);
  const statusField = polling.statusField ?? "status";
  const taskIdField = polling.taskIdField ?? "taskId";
  const completed = new Set((polling.completedValues ?? DEFAULT_COMPLETED).map((v) => v.toLowerCase()));
  const failed = new Set((polling.failedValues ?? DEFAULT_FAILED).map((v) => v.toLowerCase()));
  const maxAttempts = polling.maxAttempts ?? 180;
  const intervalMs = polling.intervalMs ?? 1500;
  const initialTaskId = payload[taskIdField] ?? payload.id;

  for (let attempt = 0; attempt < maxAttempts; attempt++) {
    const rawStatus = payload[statusField];
    const status = typeof rawStatus === "string" ? rawStatus.toLowerCase() : "";
    if (failed.has(status)) {
      const msg = typeof payload.error === "string" ? payload.error : `MCP task failed (${status})`;
      throw new OxitoneError(ErrorCode.PluginHostCrashed, msg);
    }
    const taskId = payload[taskIdField] ?? payload.id ?? initialTaskId;
    if (!status || completed.has(status) || typeof taskId !== "string" || !taskId) {
      return current;
    }
    context.reportProgress?.(`${status} (${attempt + 1})`);
    await sleep(intervalMs, context.signal);
    current = await transport.callTool(polling.statusTool, {
      [polling.statusArgField ?? taskIdField]: taskId,
    });
    payload = extractPayload(current);
  }
  throw new OxitoneError(ErrorCode.PluginHostTimeout, "MCP task polling timed out");
}

function extensionFrom(hint: string, mime?: string): string {
  const ext = extname(hint.split("?")[0] ?? "").toLowerCase();
  if ([".wav", ".flac", ".mp3", ".ogg", ".aif", ".aiff", ".m4a"].includes(ext)) return ext;
  if (mime?.includes("flac")) return ".flac";
  if (mime?.includes("mpeg") || mime?.includes("mp3")) return ".mp3";
  if (mime?.includes("ogg")) return ".ogg";
  return ".wav";
}

async function materializeAudio(
  source: { path?: string; url?: string; base64?: string; mimeType?: string },
  stemName: string,
  index: number,
  context: GeneratorRunContext,
): Promise<string> {
  const safeBase = stemName.replace(/[^a-zA-Z0-9._-]+/g, "-").replace(/^-+|-+$/g, "") || `audio-${index}`;
  if (source.path) {
    const info = await lstat(source.path);
    if (!info.isFile() || info.size > MAX_AUDIO_BYTES) {
      throw new OxitoneError(ErrorCode.BudgetExceeded, "Generated audio file exceeds 256 MiB or is not a regular file");
    }
    const target = join(context.stagingDir, `${index}-${safeBase}${extensionFrom(source.path, source.mimeType)}`);
    await copyFile(source.path, target);
    return target;
  }
  if (source.url) {
    const parsed = new URL(source.url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      throw new OxitoneError(ErrorCode.AssetUnavailable, "Generated audio URL must use http:// or https://");
    }
    const response = await fetch(parsed, { signal: context.signal });
    if (!response.ok) {
      throw new OxitoneError(ErrorCode.AssetUnavailable, `Failed to download generated audio (${response.status})`);
    }
    const declaredLength = Number(response.headers.get("content-length"));
    if (Number.isFinite(declaredLength) && declaredLength > MAX_AUDIO_BYTES) {
      throw new OxitoneError(ErrorCode.BudgetExceeded, "Downloaded audio size is invalid or exceeds 256 MiB");
    }
    const chunks: Uint8Array[] = [];
    let total = 0;
    if (response.body) {
      for await (const chunk of response.body) {
        total += chunk.byteLength;
        if (total > MAX_AUDIO_BYTES) {
          throw new OxitoneError(ErrorCode.BudgetExceeded, "Downloaded audio size is invalid or exceeds 256 MiB");
        }
        chunks.push(chunk);
      }
    } else {
      const buf = new Uint8Array(await response.arrayBuffer());
      total = buf.byteLength;
      if (total > MAX_AUDIO_BYTES) {
        throw new OxitoneError(ErrorCode.BudgetExceeded, "Downloaded audio size is invalid or exceeds 256 MiB");
      }
      chunks.push(buf);
    }
    if (total === 0) {
      throw new OxitoneError(ErrorCode.BudgetExceeded, "Downloaded audio size is invalid or exceeds 256 MiB");
    }
    const target = join(
      context.stagingDir,
      `${index}-${safeBase}${extensionFrom(parsed.pathname, response.headers.get("content-type") ?? source.mimeType)}`,
    );
    await writeFile(target, Buffer.concat(chunks));
    return target;
  }
  if (source.base64) {
    const bytes = Buffer.from(source.base64, "base64");
    if (bytes.byteLength === 0 || bytes.byteLength > MAX_AUDIO_BYTES) {
      throw new OxitoneError(ErrorCode.BudgetExceeded, "Decoded audio payload is empty or exceeds 256 MiB");
    }
    const target = join(context.stagingDir, `${index}-${safeBase}${extensionFrom("", source.mimeType)}`);
    await writeFile(target, bytes);
    return target;
  }
  throw new OxitoneError(ErrorCode.AssetUnavailable, "MCP audio item had no path, url, or base64 payload");
}

/** Normalize MCP tool results (audio takes, multi-track stems, or patterns) into staged outputs. */
export async function normalizeMcpOutput(
  result: McpCallResult,
  input: GeneratorRunInput,
  context: GeneratorRunContext,
): Promise<GeneratorRunOutput> {
  const payload = extractPayload(result);
  if (payload.kind === "pattern" || Array.isArray(payload.notes)) {
    const rawNotes = Array.isArray(payload.notes) ? payload.notes : [];
    const notes = rawNotes.slice(0, 16_384).map((note) => {
      const parsed = sourceNoteSchema.safeParse(note);
      if (!parsed.success) {
        throw new OxitoneError(ErrorCode.DraftInvalid, "Generated pattern contained invalid note data");
      }
      return parsed.data;
    });
    if (notes.length === 0) {
      throw new OxitoneError(ErrorCode.DraftInvalid, "Generated pattern contained no notes");
    }
    const maxEnd = notes.reduce((acc, note) => Math.max(acc, note.start + note.duration), 0);
    const lengthBeats =
      typeof payload.lengthBeats === "number" && Number.isFinite(payload.lengthBeats) && payload.lengthBeats > 0
        ? Math.max(payload.lengthBeats, maxEnd)
        : Math.max(input.musicalContext.durationBeats, maxEnd, 1);
    const label = typeof payload.label === "string" && payload.label.trim() ? payload.label.trim() : input.actionId;
    return { kind: "pattern", label, lengthBeats, notes };
  }

  if (payload.kind === "audioStems" || Array.isArray(payload.stems)) {
    const rawStems = Array.isArray(payload.stems) ? payload.stems : [];
    if (rawStems.length === 0) throw new OxitoneError(ErrorCode.AssetUnavailable, "MCP stem result contained no stems");
    const stems: { name: string; path: string }[] = [];
    for (const [index, entry] of rawStems.slice(0, 32).entries()) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      const name = typeof item.name === "string" && item.name.trim() ? item.name.trim() : `Stem ${index + 1}`;
      const path = await materializeAudio(
        {
          ...(typeof item.path === "string" ? { path: item.path } : {}),
          ...(typeof item.url === "string" ? { url: item.url } : {}),
          ...(typeof item.audioUrl === "string" ? { url: item.audioUrl } : {}),
          ...(typeof item.base64 === "string" ? { base64: item.base64 } : {}),
          ...(typeof item.mimeType === "string" ? { mimeType: item.mimeType } : {}),
        },
        name,
        index,
        context,
      );
      stems.push({ name, path });
    }
    if (stems.length === 0) {
      throw new OxitoneError(ErrorCode.AssetUnavailable, "MCP stem result contained no valid stems");
    }
    const label = typeof payload.label === "string" && payload.label.trim() ? payload.label.trim() : "Stems";
    return {
      kind: "audioStems",
      label,
      stems,
      ...(typeof payload.durationBeats === "number" && payload.durationBeats > 0
        ? { durationBeats: payload.durationBeats }
        : {}),
    };
  }

  const rawTakes: Record<string, unknown>[] = [];
  if (Array.isArray(payload.takes)) {
    for (const item of payload.takes)
      if (typeof item === "object" && item !== null) rawTakes.push(item as Record<string, unknown>);
  } else if (Array.isArray(payload.audioUrls)) {
    for (const [index, url] of payload.audioUrls.entries()) {
      if (typeof url === "string") rawTakes.push({ label: `Take ${index + 1}`, url });
    }
  } else if (
    typeof payload.audioUrl === "string" ||
    typeof payload.url === "string" ||
    typeof payload.path === "string"
  ) {
    rawTakes.push(payload);
  } else {
    for (const item of result.content ?? []) {
      if (typeof item !== "object" || item === null) continue;
      const block = item as Record<string, unknown>;
      if (block.type === "audio" && typeof block.data === "string") {
        rawTakes.push({
          label: "MCP Audio",
          base64: block.data,
          ...(typeof block.mimeType === "string" ? { mimeType: block.mimeType } : {}),
        });
      }
    }
  }
  if (rawTakes.length === 0) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "MCP tool returned no recognizable audio or pattern artifact");
  }
  const takes: { label: string; path: string; durationBeats?: number }[] = [];
  for (const [index, item] of rawTakes.slice(0, 16).entries()) {
    const label = typeof item.label === "string" && item.label.trim() ? item.label.trim() : `Take ${index + 1}`;
    const path = await materializeAudio(
      {
        ...(typeof item.path === "string" ? { path: item.path } : {}),
        ...(typeof item.url === "string" ? { url: item.url } : {}),
        ...(typeof item.audioUrl === "string" ? { url: item.audioUrl } : {}),
        ...(typeof item.base64 === "string" ? { base64: item.base64 } : {}),
        ...(typeof item.mimeType === "string" ? { mimeType: item.mimeType } : {}),
      },
      label,
      index,
      context,
    );
    takes.push({
      label,
      path,
      ...(typeof item.durationBeats === "number" && item.durationBeats > 0
        ? { durationBeats: item.durationBeats }
        : {}),
    });
  }
  return { kind: "audioTakes", takes };
}
