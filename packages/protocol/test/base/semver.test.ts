import { describe, expect, it } from "vitest";
import {
  checkProjectFormatVersion,
  checkProtocolVersion,
  checkToolchainCompatibility,
  ErrorCode,
  isValidVersionRange,
  matchesVersionRange,
  sourceProjectConfigSchema,
} from "../../src/index.js";

describe("SemVer range and toolchain compatibility", () => {
  it("validates SemVer ranges and optional oxitone.json oxitone constraints", () => {
    expect(isValidVersionRange("^0.1.0")).toBe(true);
    expect(isValidVersionRange(">=0.1.0 <0.2.0")).toBe(true);
    expect(isValidVersionRange("not-a-range")).toBe(false);
    expect(matchesVersionRange("0.1.3", "^0.1.0")).toBe(true);
    expect(matchesVersionRange("0.2.0", "^0.1.0")).toBe(false);

    expect(
      sourceProjectConfigSchema.safeParse({
        formatVersion: 1,
        oxitone: "^0.1.0",
        entry: "src/song.ts",
      }).success,
    ).toBe(true);

    expect(
      sourceProjectConfigSchema.safeParse({
        formatVersion: 1,
        oxitone: "invalid-range",
        entry: "src/song.ts",
      }).success,
    ).toBe(false);
  });

  it("distinguishes compatible drift, CLI-behind, and project-behind toolchain states", () => {
    expect(checkToolchainCompatibility("0.1.0", "0.1.0")).toEqual({ compatible: true });
    expect(checkToolchainCompatibility("0.1.4", "0.1.1")).toEqual({ compatible: true, drift: "patch" });

    const cliBehind = checkToolchainCompatibility("0.1.0", "0.2.0");
    expect(cliBehind).toMatchObject({ compatible: false, action: "upgrade-oxitone" });

    const projectBehind = checkToolchainCompatibility("0.2.0", "0.1.0");
    expect(projectBehind).toMatchObject({ compatible: false, action: "upgrade-project" });

    expect(checkToolchainCompatibility("1.3.0", "1.1.0")).toEqual({ compatible: true, drift: "minor" });
    expect(checkToolchainCompatibility("1.1.0", "1.3.0")).toMatchObject({
      compatible: false,
      action: "upgrade-oxitone",
    });
    expect(checkToolchainCompatibility("2.0.0", "1.4.0")).toMatchObject({
      compatible: false,
      action: "upgrade-project",
    });
  });

  it("attaches remediation actions to formatVersion and protocolVersion errors", () => {
    expect(() => checkProjectFormatVersion("1.0")).not.toThrow();
    expect(() => checkProjectFormatVersion("1.1")).toThrowError(
      expect.objectContaining({
        code: ErrorCode.ProtocolVersionUnsupported,
        details: expect.objectContaining({ found: "1.1", supported: "1.0", action: "upgrade-oxitone" }),
      }),
    );
    expect(() => checkProjectFormatVersion("0.9")).toThrowError(
      expect.objectContaining({
        code: ErrorCode.ProtocolVersionUnsupported,
        details: expect.objectContaining({ found: "0.9", supported: "1.0", action: "migrate-project" }),
      }),
    );
    expect(() => checkProtocolVersion("1.99")).toThrowError(
      expect.objectContaining({
        code: ErrorCode.ProtocolVersionUnsupported,
        details: expect.objectContaining({ action: "upgrade-oxitone" }),
      }),
    );
  });
});
