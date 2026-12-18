import { execFileSync, spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { ErrorCode } from "@oxitone/protocol";
import { verifyPreviewStateCompatibility } from "../../src/preview/connection.js";
import { ProjectDocument } from "../../src/source/index.js";

const cliEntry = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const coreDir = fileURLToPath(new URL("../../../core", import.meta.url));
const cleanup: string[] = [];

afterEach(async () => {
  for (const dir of cleanup.splice(0)) {
    await rm(dir, { recursive: true, force: true });
  }
});

async function createSongFixture(options: {
  oxitoneConstraint?: string;
  fakeLocalCoreVersion?: string;
  declaredDepRange?: string;
  linkRealCore?: boolean;
}) {
  const root = await mkdtemp(join(tmpdir(), "oxitone-compat-test-"));
  cleanup.push(root);
  await mkdir(join(root, "src"), { recursive: true });
  if (options.linkRealCore) {
    await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
    await symlink(coreDir, join(root, "node_modules/@oxitone/core"), "dir");
  } else if (options.fakeLocalCoreVersion) {
    const fakePkg = join(root, "node_modules/@oxitone/core");
    await mkdir(fakePkg, { recursive: true });
    await writeFile(
      join(fakePkg, "package.json"),
      JSON.stringify({ name: "@oxitone/core", version: options.fakeLocalCoreVersion, main: "index.js" }),
    );
    await writeFile(join(fakePkg, "index.js"), "export {};\n");
  }
  await writeFile(
    join(root, "package.json"),
    JSON.stringify(
      {
        name: "compat-song",
        version: "1.0.0",
        type: "module",
        ...(options.declaredDepRange ? { dependencies: { oxitone: options.declaredDepRange } } : {}),
      },
      null,
      2,
    ),
  );
  await writeFile(
    join(root, "oxitone.json"),
    JSON.stringify(
      {
        formatVersion: 1,
        ...(options.oxitoneConstraint ? { oxitone: options.oxitoneConstraint } : {}),
        entry: "src/song.ts",
        sourceRoots: ["src"],
      },
      null,
      2,
    ),
  );
  await writeFile(
    join(root, "src/song.ts"),
    "import { Project } from '@oxitone/core';\nexport default function createProject() {\n  return new Project({ name: 'Compat Song' });\n}\n",
  );
  return root;
}

describe("source-project version compatibility preflights and explicit upgrade", () => {
  it("accepts matching oxitone.json constraints and rejects newer or older required ranges upfront", async () => {
    const okRoot = await createSongFixture({ oxitoneConstraint: "^0.1.0", linkRealCore: true });
    const doc = await ProjectDocument.open({ entry: join(okRoot, "src/song.ts"), projectRoot: okRoot });
    expect(doc.view.status).toBe("ready");
    doc.close();

    const newerRoot = await createSongFixture({ oxitoneConstraint: "^0.2.0", linkRealCore: true });
    await expect(
      ProjectDocument.open({ entry: join(newerRoot, "src/song.ts"), projectRoot: newerRoot }),
    ).rejects.toMatchObject({
      code: ErrorCode.ProtocolVersionUnsupported,
      details: expect.objectContaining({ requiredOxitone: "^0.2.0", action: "upgrade-oxitone" }),
    });

    const olderRoot = await createSongFixture({ oxitoneConstraint: "0.0.9", linkRealCore: true });
    await expect(
      ProjectDocument.open({ entry: join(olderRoot, "src/song.ts"), projectRoot: olderRoot }),
    ).rejects.toMatchObject({
      code: ErrorCode.ProtocolVersionUnsupported,
      details: expect.objectContaining({ requiredOxitone: "0.0.9", action: "upgrade-project" }),
    });
  });

  it("rejects incompatible project-local node_modules/@oxitone/core or un-installed newer package.json ranges", async () => {
    const mismatchedLocal = await createSongFixture({ fakeLocalCoreVersion: "0.2.0" });
    await expect(
      ProjectDocument.open({ entry: join(mismatchedLocal, "src/song.ts"), projectRoot: mismatchedLocal }),
    ).rejects.toMatchObject({
      code: ErrorCode.ProtocolVersionUnsupported,
      details: expect.objectContaining({ action: "upgrade-oxitone" }),
    });

    const uninstalledNewer = await createSongFixture({ declaredDepRange: "^0.3.0" });
    await expect(
      ProjectDocument.open({ entry: join(uninstalledNewer, "src/song.ts"), projectRoot: uninstalledNewer }),
    ).rejects.toMatchObject({
      code: ErrorCode.ProtocolVersionUnsupported,
      details: expect.objectContaining({ declaredDependencyRange: "^0.3.0", action: "upgrade-oxitone" }),
    });
  });

  it("checks Preview viewer engine protocol compatibility", () => {
    expect(() =>
      verifyPreviewStateCompatibility(
        {
          protocolVersion: "1.0",
          type: "state",
          revision: null,
          seenRevision: null,
          cursor: "0",
          audibleFrame: "0",
          playing: false,
          xruns: 0,
          pluginFaults: 0,
          tracks: 0,
          patterns: 0,
          documentProtocolVersion: "2.0",
          engineProtocolVersion: "1.7",
          engineVersion: "0.1.0",
        },
        true,
      ),
    ).not.toThrow();

    expect(() =>
      verifyPreviewStateCompatibility(
        {
          protocolVersion: "1.0",
          type: "state",
          revision: null,
          seenRevision: null,
          cursor: "0",
          audibleFrame: "0",
          playing: false,
          xruns: 0,
          pluginFaults: 0,
          tracks: 0,
          patterns: 0,
          documentProtocolVersion: "2.0",
          engineProtocolVersion: "1.5",
          engineVersion: "0.0.8",
        },
        true,
      ),
    ).toThrowError(expect.objectContaining({ code: ErrorCode.ProtocolVersionUnsupported }));
  });

  it("runs `oxitone project check` and `oxitone project upgrade` while preserving unrecovered save journals", async () => {
    const root = await createSongFixture({ declaredDepRange: "^0.0.9", linkRealCore: true });

    // Inject an unsupported recovery journal and verify `project check` & `project upgrade` never delete it.
    const journalDir = join(root, ".oxitone-source-save");
    const journalFile = join(journalDir, "journal.json");
    await mkdir(journalDir, { recursive: true });
    const rawJournal = JSON.stringify({ version: 99, phase: "prepared", files: [] });
    await writeFile(journalFile, rawJournal, "utf8");

    const failedCheck = spawnSync(process.execPath, [cliEntry, "project", "check", root, "--json"], {
      encoding: "utf8",
    });
    expect(failedCheck.status).toBe(1);
    const checkReport = JSON.parse(failedCheck.stdout);
    expect(checkReport.ok).toBe(false);
    expect(checkReport.recoveryJournalState).toBe("unsupported-or-corrupt");
    expect(await readFile(journalFile, "utf8")).toBe(rawJournal);

    const refusedUpgrade = spawnSync(
      process.execPath,
      [cliEntry, "project", "upgrade", root, "--no-install", "--json"],
      { encoding: "utf8" },
    );
    expect(refusedUpgrade.status).toBe(1);
    expect(await readFile(journalFile, "utf8")).toBe(rawJournal);

    // Once the recovery journal is cleared manually, explicit `project upgrade` updates manifests and verifies offline.
    await rm(journalDir, { recursive: true, force: true });
    const upgradedOut = execFileSync(
      process.execPath,
      [cliEntry, "project", "upgrade", root, "--no-install", "--json"],
      { encoding: "utf8" },
    );
    const upgraded = JSON.parse(upgradedOut);
    const targetRange =
      "^" + JSON.parse(await readFile(new URL("../../package.json", import.meta.url), "utf8")).version;
    expect(upgraded).toMatchObject({
      action: "upgraded",
      kind: "source",
      targetRange,
      verified: true,
    });
    const updatedManifest = JSON.parse(await readFile(join(root, "oxitone.json"), "utf8"));
    const updatedPkg = JSON.parse(await readFile(join(root, "package.json"), "utf8"));
    expect(updatedManifest.oxitone).toBe(targetRange);
    expect(updatedPkg.dependencies.oxitone).toBe(targetRange);
  });
});
