import { relative } from "node:path";
import { isOxi } from "../source/archive/format.js";
import type { Starter } from "./starter.js";

function shellPath(root: string) {
  const relativePath = relative(process.cwd(), root) || ".";
  const path = relativePath.startsWith("../../") ? root : relativePath;
  const safe = path.startsWith("-") ? "./" + path : path;
  return /^[a-zA-Z0-9_./-]+$/.test(safe) ? safe : "'" + safe.replaceAll("'", "'\\''") + "'";
}

export function printCreated(root: string, starter: Starter, json: boolean): void {
  const archive = isOxi(root);
  if (json) {
    console.log(JSON.stringify({ path: root, kind: archive ? "oxi" : "folder", entry: "src/song.ts", ...starter }));
    return;
  }
  const path = shellPath(root);
  const next = archive ? [`oxitone daw ${path}`] : [...(path === "." ? [] : ["cd " + path]), "oxitone daw ."];
  if (starter.template === "starter") next.push(archive ? `oxitone render ${path}` : "oxitone render");
  if (archive) next.push(`oxitone unpack ${path}`);
  console.log(
    [
      `Created ${root}`,
      `${starter.template === "starter" ? "Keys · 4 notes" : "Empty arrangement"} · ${starter.bpm} BPM · ${archive ? "Single file" : "src/song.ts"}`,
      "",
      ...next.map((line) => "  " + line),
      "",
      ...(starter.template === "empty"
        ? ["Choose + Instrument track and draw a note in the piano roll to start."]
        : []),
      "⌘E toggles Code in the DAW. ⌘S saves edits." + (archive ? "" : " Run pnpm install for local editor types."),
    ].join("\n"),
  );
}
