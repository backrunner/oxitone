import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import type { Options } from "prettier";
import { clearPrettierCacheSync, resolvePrettierConfigSync } from "./prettier-bridge.js";

const styleCache = new Map<string, Options>();

/** Clear cached resolved styles (Prettier, EditorConfig, Biome, Deno). */
export function resetSourceStyleCache(): void {
  styleCache.clear();
  clearPrettierCacheSync();
}

function stripJsonc(text: string): string {
  let out = "";
  let inString = false;
  let escape = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    const next = text[i + 1];
    if (inString) {
      out += ch;
      if (escape) escape = false;
      else if (ch === "\\") escape = true;
      else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') {
      inString = true;
      out += ch;
      continue;
    }
    if (ch === "/" && next === "/") {
      while (i < text.length && text[i] !== "\n") i++;
      if (i < text.length) out += "\n";
      continue;
    }
    if (ch === "/" && next === "*") {
      i += 2;
      while (i < text.length && !(text[i] === "*" && text[i + 1] === "/")) i++;
      i++;
      continue;
    }
    out += ch;
  }
  return stripTrailingCommas(out);
}

function stripTrailingCommas(text: string): string {
  let out = "";
  let inString = false;
  let escape = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    if (inString) {
      out += ch;
      if (escape) escape = false;
      else if (ch === "\\") escape = true;
      else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') {
      inString = true;
      out += ch;
      continue;
    }
    if (ch === ",") {
      let j = i + 1;
      while (j < text.length && /\s/.test(text[j]!)) j++;
      if (text[j] === "}" || text[j] === "]") continue;
    }
    out += ch;
  }
  return out;
}

function readJsonc(path: string): Record<string, unknown> | undefined {
  if (!existsSync(path)) return undefined;
  try {
    const parsed: unknown = JSON.parse(stripJsonc(readFileSync(path, "utf8")));
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : undefined;
  } catch {
    return undefined;
  }
}

function record(value: unknown): Record<string, unknown> | undefined {
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : undefined;
}

function mapBiomeConfig(config: Record<string, unknown>): Options | undefined {
  const formatter = record(config.formatter);
  const js = record(config.javascript);
  const jsFormatter = record(js?.formatter);
  if (!formatter && !jsFormatter) return undefined;
  if (formatter?.enabled === false || jsFormatter?.enabled === false) return undefined;
  const merged = { ...(formatter ?? {}), ...(jsFormatter ?? {}) };
  const options: Options = {};
  if (merged.indentStyle === "tab") options.useTabs = true;
  else if (merged.indentStyle === "space") options.useTabs = false;
  if (typeof merged.indentWidth === "number" && Number.isFinite(merged.indentWidth))
    options.tabWidth = merged.indentWidth;
  if (typeof merged.lineWidth === "number" && Number.isFinite(merged.lineWidth)) options.printWidth = merged.lineWidth;
  if (merged.lineEnding === "lf" || merged.lineEnding === "crlf" || merged.lineEnding === "cr")
    options.endOfLine = merged.lineEnding;
  if (merged.quoteStyle === "single") options.singleQuote = true;
  else if (merged.quoteStyle === "double") options.singleQuote = false;
  if (merged.jsxQuoteStyle === "single") options.jsxSingleQuote = true;
  else if (merged.jsxQuoteStyle === "double") options.jsxSingleQuote = false;
  const quoteProps = merged.quoteProperties ?? merged.quoteProps;
  if (quoteProps === "preserve") options.quoteProps = "preserve";
  else if (quoteProps === "asNeeded") options.quoteProps = "as-needed";
  const trailing = merged.trailingCommas ?? merged.trailingComma;
  if (trailing === "all" || trailing === "es5" || trailing === "none") options.trailingComma = trailing;
  if (merged.semicolons === "always") options.semi = true;
  else if (merged.semicolons === "asNeeded") options.semi = false;
  if (merged.arrowParentheses === "always") options.arrowParens = "always";
  else if (merged.arrowParentheses === "asNeeded") options.arrowParens = "avoid";
  if (typeof merged.bracketSpacing === "boolean") options.bracketSpacing = merged.bracketSpacing;
  return Object.keys(options).length > 0 ? options : undefined;
}

function mapDenoConfig(config: Record<string, unknown>): Options | undefined {
  const fmt = record(config.fmt);
  if (!fmt) return undefined;
  const raw = { ...(record(fmt.options) ?? {}), ...fmt };
  const options: Options = {};
  if (typeof raw.useTabs === "boolean") options.useTabs = raw.useTabs;
  if (typeof raw.indentWidth === "number" && Number.isFinite(raw.indentWidth)) options.tabWidth = raw.indentWidth;
  if (typeof raw.lineWidth === "number" && Number.isFinite(raw.lineWidth)) options.printWidth = raw.lineWidth;
  if (typeof raw.singleQuote === "boolean") options.singleQuote = raw.singleQuote;
  if (typeof raw.semiColons === "boolean") options.semi = raw.semiColons;
  if (raw.proseWrap === "always" || raw.proseWrap === "never" || raw.proseWrap === "preserve")
    options.proseWrap = raw.proseWrap;
  return Object.keys(options).length > 0 ? options : undefined;
}

function walkFallbackConfig(resolvedFile: string): Options {
  let dir = dirname(resolvedFile);
  while (true) {
    for (const file of ["biome.json", "biome.jsonc"]) {
      const parsed = readJsonc(join(dir, file));
      const mapped = parsed ? mapBiomeConfig(parsed) : undefined;
      if (mapped) return mapped;
    }
    for (const file of ["deno.json", "deno.jsonc"]) {
      const parsed = readJsonc(join(dir, file));
      const mapped = parsed ? mapDenoConfig(parsed) : undefined;
      if (mapped) return mapped;
    }
    const parent = dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return {};
}

/**
 * Resolve the project's formatting rules (Prettier + EditorConfig, then Biome / Deno),
 * returning `{}` for unconfigured projects so Prettier's standard defaults govern output.
 */
export function resolveProjectStyle(fileName: string): Options {
  const resolved = resolve(fileName);
  const cached = styleCache.get(resolved);
  if (cached) return cached;
  let options: Options | null = null;
  try {
    options = resolvePrettierConfigSync(resolved);
  } catch {
    /* Unreadable or invalid config: fall through to alternate config or Prettier defaults. */
  }
  const style = options ?? walkFallbackConfig(resolved);
  styleCache.set(resolved, style);
  return style;
}
