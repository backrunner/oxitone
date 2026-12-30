import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  cliExecutable,
  isSource,
  launchPaths,
  modulePath,
  newProjectPath,
  projectFile,
  projectLocation,
  sourceOptions,
  suggestedModule,
} from "../src/project-paths";

describe("Oxitone project paths", () => {
  it("shows the durable project and relative sources while retaining the exact buffer paths", () => {
    const projectRoot = "/tmp/oxitone-oxi-session";
    const entry = join(projectRoot, "src/song.ts");
    const helper = join(projectRoot, "src/intro/lead.mts");
    const files = [entry, helper, join(projectRoot, "oxitone.json")].map((path) => ({ path, text: "" }));
    const document = { projectRoot, entry, files };
    const archive = { ...document, archivePath: "/music/新歌.oxi" };
    expect(projectLocation(archive)).toBe(archive.archivePath);
    expect(projectLocation(document)).toBe(projectRoot);
    expect(projectLocation({ ...document, files: files.slice(0, 2) })).toBe(entry);
    expect(sourceOptions(archive).map((item) => item.label)).toEqual([
      "src/song.ts",
      "src/intro/lead.mts",
      "oxitone.json",
    ]);
    expect(sourceOptions(archive, true)).toEqual([{ label: "src/intro/lead.mts", path: helper }]);
  });
  it("uses the desktop naming rules for a new file or folder", () => {
    expect(newProjectPath("/music/新歌 v2", "archive")).toBe("/music/新歌 v2.oxi");
    expect(newProjectPath("/music/First.OXI", "archive")).toBe("/music/First.OXI");
    expect(newProjectPath("/music/New song", "folder")).toBe("/music/New song");
    expect(() => newProjectPath("/music/Invalid.OXI", "folder")).toThrow("without .oxi");
  });

  it("runs an installed CLI without auto-installing or searching beyond the trusted workspace", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-cli-path-"));
    try {
      const workspace = join(root, "My workspace");
      const project = join(workspace, "新工程");
      const install = async (directory: string) => {
        const bin = join(directory, "node_modules/.bin");
        await mkdir(bin, { recursive: true });
        const file = join(bin, "oxitone");
        await writeFile(file, "#!/bin/sh\nexit 0\n", { mode: 0o755 });
        return file;
      };
      await mkdir(project, { recursive: true });
      await install(root);
      expect(await cliExecutable("", project, workspace)).toBe("oxitone");
      expect(await cliExecutable("", root, workspace)).toBe("oxitone");
      const hoisted = await install(workspace);
      expect(await cliExecutable("", project, workspace)).toBe(hoisted);
      const local = await install(project);
      expect(await cliExecutable("", project, workspace)).toBe(local);
      expect(await cliExecutable("", project)).toBe("oxitone");
      expect(await cliExecutable("/tool with spaces/node", project, workspace)).toBe("/tool with spaces/node");
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });

  it("suggests a free name next to the entry and resolves explicit project paths only once", () => {
    const doc = {
      projectRoot: "/project",
      entry: "/project/src/song.ts",
      files: [{ path: "/project/src/Part-1.ts", text: "" }],
    };
    expect(suggestedModule(doc)).toBe("src/part-2.ts");
    expect(modulePath(doc, "intro.mts")).toBe("/project/src/intro.mts");
    expect(modulePath(doc, "src/intro.mts")).toBe("/project/src/intro.mts");
    expect(modulePath(doc, "/project/b/intro.mts")).toBe("/project/b/intro.mts");
    expect(modulePath(doc, "intro.mts", "/project/b/old.ts")).toBe("/project/b/intro.mts");
    expect(modulePath(doc, "src/intro.mts", "/project/b/old.ts")).toBe("/project/src/intro.mts");
    expect(suggestedModule({ projectRoot: "/project", files: [] })).toBe("part-1.ts");
  });

  it("only offers source types that the document can edit", () => {
    for (const name of ["index.ts", "lead.mts"]) expect(isSource(name)).toBe(true);
    for (const name of ["api.d.ts", "api.d.mts", "a.tsx", "a.cts", ".mts", "both.json", "demo.js"]) {
      expect(projectFile(name)).toBe(false);
    }
    for (const name of ["song.oxi", "夜航.OXI", "oxitone.json"]) {
      expect(projectFile(name)).toBe(true);
      expect(isSource(name)).toBe(false);
    }
  });

  it("identifies the writable scope across a starter's manifest, entry and helpers", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-launch-"));
    try {
      const manifest = join(root, "oxitone.json");
      const main = join(root, "src/song.ts");
      const other = join(root, "music/lead.ts");
      await mkdir(join(root, "src"));
      await mkdir(join(root, "music"));
      await writeFile(main, "");
      await writeFile(other, "");
      await writeFile(
        manifest,
        JSON.stringify({
          formatVersion: 1,
          entry: "src/song.ts",
          sourceRoots: ["src", "music"],
          exclude: ["music/build"],
        }),
      );
      for (const path of [root, manifest, main, other]) {
        const layout = await launchPaths(path);
        expect(layout.cwd).toBe(root);
        expect(layout.target).toBe(manifest);
        expect(layout.linked).toBe(path === other ? other : main);
        for (const owned of [main, other, manifest]) expect(layout.includes(owned)).toBe(true);
        for (const external of ["music/build/demo.ts", "src2/keys.ts"]) {
          expect(layout.includes(join(root, external))).toBe(false);
        }
      }
      const archive = join(root, "single.oxi");
      await writeFile(archive, "");
      const layout = await launchPaths(archive);
      expect(layout.target).toBe(archive);
      expect(layout.linked).toBeUndefined();
      expect(layout.includes(archive)).toBe(true);
      expect(layout.includes(main)).toBe(false);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });
});
