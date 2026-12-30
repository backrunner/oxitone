import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const enter = "\r";
const down = "\x1b[B";
type Step = [prompt: string, input: string];

describe.runIf(process.platform === "darwin")("create in a terminal", () => {
  let cwd: string;
  beforeEach(() => {
    cwd = realpathSync(mkdtempSync(join(tmpdir(), "oxitone-terminal-")));
  });
  afterEach(() => rmSync(cwd, { recursive: true, force: true }));

  /** macOS Expect drives a real PTY, including raw mode, cursor movement and SIGINT. */
  function setup(steps: Step[], columns = 80, term = "xterm-256color") {
    const env = {
      ...process.env,
      TERM: term,
      NO_COLOR: "1",
      OXITONE_NO_UPDATE_CHECK: "1",
      HOME: cwd,
      CLI: cli,
      NODE: process.execPath,
    };
    const script = [
      "set timeout 4",
      'set stty_init "cols ' + columns + ' rows 24"',
      "spawn -noecho $env(NODE) $env(CLI) create",
    ];
    for (const [index, [prompt, input]] of steps.entries()) {
      Object.assign(env, { ["PROMPT" + index]: prompt, ["INPUT" + index]: input });
      script.push(
        "expect {",
        "  -exact $env(PROMPT" + index + ") {send -- $env(INPUT" + index + ")}",
        "  timeout {exit 124}",
        "  eof {exit 125}",
        "}",
      );
    }
    script.push("expect {", "  eof {}", "  timeout {exit 124}", "}", 'puts "create-exit=[lindex [wait] 3]"');
    return execFileSync("/usr/bin/expect", ["-c", script.join("\n")], { cwd, env, timeout: 12000, encoding: "utf8" });
  }

  it("accepts the defaults and prints working commands", () => {
    const log = setup([
      ["Project path (my-song)", enter],
      ["Edit TypeScript", enter],
      ["Four editable notes", enter],
      ["Tempo in BPM", enter],
    ]);
    expect(log).toContain("create-exit=0");
    expect(log).toContain("cd my-song");
    expect(log).toContain("oxitone render");
    expect(readFileSync(join(cwd, "my-song/src/song.ts"), "utf8")).toContain("setTempo(120)");
  });

  it("handles a path collision, arrows, numbers and invalid tempo without writing rejected choices", () => {
    writeFileSync(join(cwd, "Full.oxi"), "keep");
    const log = setup([
      ["Project path", "Full.oxi" + enter],
      ["Project path", "Aria's 曲" + enter],
      ["Edit TypeScript", down + enter],
      ["Four editable notes", "2" + enter],
      ["Tempo in BPM", "2" + enter],
      ["Tempo in BPM", "132.5" + enter],
    ]);
    expect(log).toContain("Destination already exists");
    expect(log).toContain("between 20 and 999");
    expect(log).toContain("Empty arrangement · 132.5 BPM");
    expect(log).toContain("oxitone daw 'Aria'\\''s 曲.oxi'");
    expect(log).toContain("+ Instrument track");
    expect(log).toContain("create-exit=0");
    expect(readFileSync(join(cwd, "Full.oxi"), "utf8")).toBe("keep");
    expect(readdirSync(cwd).sort()).toEqual(["Aria's 曲.oxi", "Full.oxi"]);
  });

  it("keeps a repeated separator after ~ inside the chosen home and accepts a typed archive", () => {
    const log = setup([
      ["Project path", "~//Room 2.oxi" + enter],
      ["Four editable notes", enter],
      ["Tempo in BPM", "110" + enter],
    ]);
    expect(log).toContain("create-exit=0");
    expect(log).not.toContain("Edit TypeScript");
    expect(log).toContain("oxitone render 'Room 2.oxi'");
    expect(readdirSync(cwd)).toEqual(["Room 2.oxi"]);
  });

  it.each(["dumb", "xterm-256color"])("uses line prompts for a small %s terminal", (term) => {
    const log = setup(
      [
        ["Project path", "Narrow" + enter],
        ["Storage (1)", "3" + enter],
        ["Storage (1)", "1" + enter],
        ["Start with (1)", "2" + enter],
        ["Tempo in BPM", enter],
      ],
      38,
      term,
    );
    expect(log).toContain("Choose 1 or 2");
    expect(log).toContain("Folder  ·  Source files");
    expect(log).toContain("Single .oxi  ·  All in one");
    expect(log).not.toContain("(1/2) (1)");
    expect(log).not.toContain("\x1b[3A");
    expect(log).toContain("create-exit=0");
    expect(readFileSync(join(cwd, "Narrow/src/song.ts"), "utf8")).not.toContain("addChannel");
  });

  it("keeps each choice on a single line at 28 columns and accepts Enter for both defaults", () => {
    const log = setup(
      [
        ["Project path", enter],
        ["Storage (1)", enter],
        ["Start with (1)", enter],
        ["Tempo in BPM", enter],
      ],
      28,
    );
    const choices = log.split(/\r?\n/).filter((line) => /^ {2}[12] {2}/.test(line));
    expect(choices).toHaveLength(4);
    expect(choices.every((line) => line.trimEnd().length < 28)).toBe(true);
    expect(log).toContain("4 notes");
    expect(log).toContain("0 tracks");
    expect(log).toContain("create-exit=0");
    expect(readFileSync(join(cwd, "my-song/src/song.ts"), "utf8")).toContain("addChannel");
  });

  it.each([
    { field: "path", steps: [["Project path", "\x03"]] },
    {
      field: "storage",
      steps: [
        ["Project path", enter],
        ["Edit TypeScript", "\x1b"],
      ],
    },
    {
      field: "tempo",
      steps: [
        ["Project path", "Discard.oxi" + enter],
        ["Four editable notes", enter],
        ["Tempo in BPM", "92\x1b"],
      ],
    },
    {
      field: "template",
      steps: [
        ["Project path", "Cancelled.oxi" + enter],
        ["Four editable notes", "\x03"],
      ],
    },
  ] satisfies { field: string; steps: Step[] }[])("cancels at $field without changes", ({ steps }) => {
    const log = setup(steps);
    expect(log).toContain("Cancelled. No project created.");
    expect(log).toContain("create-exit=130");
    expect(readdirSync(cwd)).toEqual([]);
  });
});
