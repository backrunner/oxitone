import type { Options } from "prettier";
import { dedentEmitted, reindentEmitted } from "./fragment-layout.js";
import { formatWithPrettierSync } from "./prettier-bridge.js";
import { resetSourceStyleCache, resolveProjectStyle } from "./style-config.js";
export { reindentEmitted };

/**
 * Emitted edits conform to the project's configured code style (Prettier,
 * EditorConfig, Biome, or Deno) and fall back to Prettier's defaults when the
 * project has no formatting configuration.
 */

/** Drop resolved styles when the workspace may have changed (new roots, tests). */
export function resetSourceFormatCache(): void {
  resetSourceStyleCache();
}

function indentColumns(indent: string, tabWidth: number): number {
  let columns = 0;
  for (const ch of indent) columns += ch === "\t" ? tabWidth : 1;
  return columns;
}

export function sourceFormatOptions(fileName: string, _text = "", indent = ""): Options {
  const resolved = resolveProjectStyle(fileName);
  const tabWidth = resolved.tabWidth ?? 2;
  const printWidth = resolved.printWidth ?? 80;
  return {
    ...resolved,
    ...(indent.length > 0 ? { printWidth: Math.max(20, printWidth - indentColumns(indent, tabWidth)) } : {}),
    filepath: fileName,
    // Tags such as html/css may be arbitrary user functions consuming raw text.
    embeddedLanguageFormatting: "off",
  };
}

function print(fileName: string, text: string, program: string, indent = ""): string | undefined {
  try {
    return formatWithPrettierSync(fileName, program, {
      ...sourceFormatOptions(fileName, text, indent),
      parser: "typescript",
    });
  } catch {
    return undefined;
  }
}

/**
 * Format one complete expression at base indent zero. The expression is wrapped
 * in a declaration so object literals and comma expressions stay expressions;
 * when the declaration itself wraps, its continuation indent is removed again.
 */
export function formatSourceExpression(fileName: string, text: string, expression: string, indent = ""): string {
  const options = sourceFormatOptions(fileName, text, indent);
  let out: string;
  try {
    out = formatWithPrettierSync(fileName, `const __oxitone = ${expression};`, { ...options, parser: "typescript" });
  } catch {
    return expression;
  }
  const at = out.indexOf("=");
  if (at < 0) return expression;
  let body = out.slice(at + 1);
  if (/^\r?\n/.test(body)) {
    const unit = options.useTabs ? "\t" : " ".repeat(options.tabWidth ?? 2);
    body = dedentEmitted(fileName, body, unit);
  }
  body = body.trim().replace(/;+$/, "");
  return body || expression;
}

/** Format a call argument list (one or more arguments), keeping prettier's separators. */
export function formatSourceArguments(fileName: string, text: string, args: string, indent = ""): string {
  const out = print(fileName, text, `__oxitone(${args});`, indent);
  if (out === undefined || !out.startsWith("__oxitone(")) return args;
  const close = out.lastIndexOf(")");
  if (close < "__oxitone(".length) return args;
  return out.slice("__oxitone(".length, close);
}

/** Format a complete statement such as an import or an expression statement. */
export function formatSourceStatement(fileName: string, text: string, statement: string, indent = ""): string {
  return print(fileName, text, statement, indent)?.trim() ?? statement;
}

/** Format the enclosing statement(s) around `[rangeStart, rangeEnd]` using resolved project rules. */
function formatSourceRange(fileName: string, code: string, rangeStart: number, rangeEnd: number): string {
  const options = sourceFormatOptions(fileName, code);
  try {
    return formatWithPrettierSync(fileName, code, {
      ...(options.endOfLine === undefined ? { endOfLine: code.includes("\r\n") ? "crlf" : "lf" } : {}),
      ...options,
      rangeStart,
      rangeEnd,
      parser: "typescript",
    });
  } catch {
    return code;
  }
}

/**
 * Splice a formatted expression and optional import patches, then range-format
 * its enclosing statement so outer containers wrap cleanly under project rules.
 */
export function replaceSourceExpression(
  fileName: string,
  text: string,
  start: number,
  end: number,
  expression: string,
  patches: readonly ({ readonly at: number; readonly text: string } | undefined)[] = [],
): string {
  const indent = text.slice(text.lastIndexOf("\n", start - 1) + 1, start).match(/^[\t ]*/)?.[0] ?? "";
  const newline = text.includes("\r\n") ? "\r\n" : "\n";
  const replacement = reindentEmitted(
    fileName,
    formatSourceExpression(fileName, text, expression, indent),
    newline,
    indent,
  );
  let result = text.slice(0, start) + replacement + text.slice(end);
  let delta = 0;
  const active = patches
    .filter((patch): patch is { readonly at: number; readonly text: string } => patch !== undefined)
    .sort((a, b) => b.at - a.at);
  for (const patch of active) {
    if (patch.at > start) {
      throw new Error(`Invalid patch offset ${patch.at} after replaced expression start ${start}`);
    }
    result = result.slice(0, patch.at) + patch.text + result.slice(patch.at);
    delta += patch.text.length;
  }
  return formatSourceRange(fileName, result, start + delta, start + delta + replacement.length);
}
