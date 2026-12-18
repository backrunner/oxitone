/** Package a browsable set of original native windows. Include the corresponding OXI, never the test directories or logs. */
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { groups, instruments, title, visualizers } from "./catalog.mjs";
import { capture, devices, verifiedImage } from "./captures.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const report = join(root, "target/daw-review/release");
const name = "Oxitone Panels";
const themes = ["dark", "light-narrow"];
const run = (command, args) => execFileSync(command, args, { cwd: root, stdio: "inherit" });

if (!process.argv.includes("--from-captures")) {
  for (const theme of themes) capture(theme);
}

function collect(destination) {
  const examples = join(destination, "examples");
  mkdirSync(examples);
  for (const theme of themes) {
    const directory = join(destination, theme);
    mkdirSync(directory);
    for (const id of devices) {
      const image = verifiedImage(id, theme);
      const file = join(examples, id + ".oxi");
      const source = image.slice(0, -4) + ".oxi";
      if (theme === "dark") copyFileSync(source, file);
      else if (!readFileSync(source).equals(readFileSync(file))) throw new Error("Different project for " + id);
      copyFileSync(image, join(directory, id + ".png"));
    }
  }
}

function buildViewer(destination) {
  const markup = groups.map(([label, ids]) => {
    const entries = ids.map((id) => {
      const index = String(devices.indexOf(id) + 1).padStart(2, "0");
      return `<button type="button" data-id="${id}" data-instrument="${instruments.includes(id)}" data-live="${visualizers.includes(id)}"><small>${index}</small>${title(id)}</button>`;
    });
    return `<section><h2>${label} <span>${ids.length}</span></h2>${entries.join("")}</section>`;
  });
  const template = readFileSync(new URL("viewer.html", import.meta.url), "utf8");
  const mark = readFileSync(join(root, "assets/brand/oxitone-logo-dark.svg"), "utf8").replace(
    'aria-labelledby="title desc"',
    'aria-labelledby="title" aria-describedby="desc"',
  );
  // WebKit treats neighboring file: URLs as different origins and navigates away
  // from the catalog instead of honoring download. Keep a local, inert copy.
  const projects = Object.fromEntries(
    devices.map((id) => [id, readFileSync(join(destination, "examples", id + ".oxi"), "base64")]),
  );
  writeFileSync(
    join(destination, "index.html"),
    template
      .replace("<!-- mark -->", mark)
      .replace("<!-- catalog -->", markup.join("\n"))
      .replace(
        "<!-- projects -->",
        `<script type="application/json" id="projects">${JSON.stringify(projects)}</script>`,
      )
      .replace("@count@", devices.length),
  );
  for (const file of ["panel.css", "viewer.css", "viewer.js"]) {
    copyFileSync(new URL(file, import.meta.url), join(destination, file));
  }
}

mkdirSync(report, { recursive: true });
const stage = mkdtempSync(join(report, ".panel-gallery-"));
const backup = join(stage, "previous");
const output = join(report, name);
try {
  const collection = join(stage, name);
  mkdirSync(collection);
  collect(collection);
  buildViewer(collection);
  const zip = join(stage, "panels.zip");
  run("/usr/bin/ditto", ["-c", "-k", "--norsrc", "--noextattr", "--keepParent", collection, zip]);
  run("/usr/bin/unzip", ["-tq", zip]);
  if (existsSync(output)) renameSync(output, backup);
  try {
    renameSync(collection, output);
  } catch (error) {
    if (existsSync(backup)) renameSync(backup, output);
    throw error;
  }
  renameSync(zip, output + ".zip");
  console.log(`${devices.length} devices · ${devices.length * themes.length} native captures · ${output}/index.html`);
} finally {
  if (!existsSync(backup) || existsSync(output)) rmSync(stage, { recursive: true, force: true });
}
