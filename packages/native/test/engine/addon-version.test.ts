import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ErrorCode, PROTOCOL_VERSION } from "@oxitone/protocol";
import { getNativeAddonInfo, verifyAddonCompatibility } from "../../src/index.js";

describe("native addon compatibility handshake", () => {
  it("reports the loaded native addon protocol and engine version", () => {
    const info = getNativeAddonInfo();
    expect(info.protocolVersion).toBe(PROTOCOL_VERSION);
    const manifest = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8"));
    expect(info.engineVersion).toBe(manifest.version);
    expect(info.path.length).toBeGreaterThan(0);
  });

  it("rejects mismatched protocol or breaking engine versions", () => {
    expect(() =>
      verifyAddonCompatibility(
        {
          getProtocolVersion: () => "1.5",
          getEngineVersion: () => "0.1.0",
        },
        "/fake/oxitone.node",
        "0.1.0",
      ),
    ).toThrowError(expect.objectContaining({ code: ErrorCode.ProtocolVersionUnsupported }));

    expect(() =>
      verifyAddonCompatibility(
        {
          getProtocolVersion: () => PROTOCOL_VERSION,
          getEngineVersion: () => "0.2.0",
        },
        "/fake/oxitone.node",
        "0.1.0",
      ),
    ).toThrowError(expect.objectContaining({ code: ErrorCode.ProtocolVersionUnsupported }));

    expect(
      verifyAddonCompatibility(
        {
          getProtocolVersion: () => PROTOCOL_VERSION,
          getEngineVersion: () => "0.1.4",
        },
        "/fake/oxitone.node",
        "0.1.0",
      ),
    ).toEqual({
      path: "/fake/oxitone.node",
      protocolVersion: PROTOCOL_VERSION,
      engineVersion: "0.1.4",
    });
  });
});
