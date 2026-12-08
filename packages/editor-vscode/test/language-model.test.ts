import { describe, expect, it } from "vitest";
import { completionsForLinePrefix, mapDocumentDiagnostic } from "../src/language-model";

describe("Oxitone VS Code language support model", () => {
  it("provides contextual completions for project, track, channel, bus, automation, and top-level symbols", () => {
    expect(completionsForLinePrefix("project.").some((c) => c.label === "addChannel")).toBe(true);
    expect(completionsForLinePrefix("mainTrack.pat").some((c) => c.label === "pattern")).toBe(true);
    expect(completionsForLinePrefix("leadChannel.au").some((c) => c.label === "automate")).toBe(true);
    expect(completionsForLinePrefix("drumBus.se").some((c) => c.label === "sendTo")).toBe(true);
    expect(completionsForLinePrefix("project.master.ad").some((c) => c.label === "addEffect")).toBe(true);
    expect(completionsForLinePrefix("a.ch").some((c) => c.label === "chance")).toBe(true);
    expect(completionsForLinePrefix("const synth = wave").some((c) => c.label === "wavetable")).toBe(true);
  });

  it("maps Document Service diagnostics onto concrete source files and 0-based lines/columns", () => {
    const files = ["/proj/src/index.ts", "/proj/src/drums.ts"];
    const direct = mapDocumentDiagnostic(
      { code: "SourceError", message: "Unexpected token", file: "/proj/src/drums.ts", line: 12, column: 5 },
      files[0]!,
      files,
    );
    expect(direct).toEqual({
      filePath: "/proj/src/drums.ts",
      line: 11,
      column: 4,
      message: "Unexpected token",
      code: "SourceError",
    });

    const parsed = mapDocumentDiagnostic(
      { code: "SourceError", message: "src/drums.ts:8:3 - SyntaxError" },
      files[0]!,
      files,
    );
    expect(parsed).toEqual({
      filePath: "/proj/src/drums.ts",
      line: 7,
      column: 2,
      message: "src/drums.ts:8:3 - SyntaxError",
      code: "SourceError",
    });

    expect(mapDocumentDiagnostic(undefined, files[0]!, files)).toBeUndefined();
  });
});
