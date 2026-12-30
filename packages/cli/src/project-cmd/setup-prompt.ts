import { emitKeypressEvents, type Key } from "node:readline";
import { createInterface } from "node:readline/promises";
import { stdin as input, stderr as output } from "node:process";

export class Cancelled extends Error {}

const minimal = process.env.TERM === "dumb";
const columns = () => output.columns || 36;
const accent = (label: string) =>
  minimal || process.env.NO_COLOR !== undefined ? label : "\x1b[36;1m" + label + "\x1b[0m";

export function intro(): void {
  output.write("\n" + accent("Oxitone") + "   New project\n");
  output.write(
    columns() < 42 ? "Enter for defaults\nCtrl+C cancels\n\n" : "Enter accepts defaults  ·  Ctrl+C cancels\n\n",
  );
}

export async function field(label: string, fallback: string): Promise<string> {
  const controller = new AbortController();
  const line = createInterface({ input, output, terminal: !minimal, escapeCodeTimeout: 60 });
  const stop = () => controller.abort();
  const escape = (_value: string, key: Key) => {
    if (key.name === "escape") stop();
  };
  line.once("SIGINT", stop);
  line.once("close", stop);
  if (minimal) process.once("SIGINT", stop);
  input.on("keypress", escape);
  try {
    const value = await line.question(accent(label) + " (" + fallback + ")  ", { signal: controller.signal });
    return value.trim() || fallback;
  } catch (error) {
    if (controller.signal.aborted) throw new Cancelled();
    throw error;
  } finally {
    input.off("keypress", escape);
    if (minimal) process.off("SIGINT", stop);
    line.close();
  }
}

type Choice = readonly [name: string, description: string, compact: string];

function choiceText([name, description, compact]: Choice, room: number): string {
  // Menu copy uses single-column characters. Reserve the prefix and the right margin.
  for (const detail of [description, compact]) {
    const text = name + "  ·  " + detail;
    if (text.length <= room) return text;
  }
  return name;
}

export async function choose(label: string, first: Choice, second: Choice): Promise<0 | 1> {
  const width = columns();
  const choices = [choiceText(first, width - 6), choiceText(second, width - 6)] as const;
  if (minimal || width < 48) {
    output.write("  1  " + choices[0] + "\n  2  " + choices[1] + "\n");
    for (;;) {
      const answer = await field(label, "1");
      if (answer === "1" || answer === "2") return answer === "1" ? 0 : 1;
      output.write("Choose 1 or 2.\n");
    }
  }
  emitKeypressEvents(input);
  const wasRaw = input.isRaw;
  input.setRawMode(true);
  input.resume();
  let current: 0 | 1 = 0;
  let confirmed = false;
  const draw = () => {
    let frame = "\r\x1b[2K" + accent(label) + "   ↑ ↓ or 1 / 2  ·  Enter to select\n";
    for (const [i, text] of choices.entries()) {
      frame += "\x1b[2K" + (i === current ? accent("  › " + text) : "    " + text) + "\n";
    }
    output.write(frame + "\x1b[3A");
  };
  try {
    draw();
    return await new Promise<0 | 1>((resolve, reject) => {
      const onKey = (value: string, key: Key) => {
        const cancel = key.name === "escape" || (key.ctrl && (key.name === "c" || key.name === "d"));
        if (key.name === "return" || key.name === "enter" || cancel) {
          input.off("keypress", onKey);
          if (cancel) reject(new Cancelled());
          else {
            confirmed = true;
            resolve(current);
          }
        } else if (value === "1" || value === "2") {
          current = value === "1" ? 0 : 1;
          draw();
        } else if (["left", "right", "up", "down", "tab", "space"].includes(key.name ?? "")) {
          current = current === 0 ? 1 : 0;
          draw();
        }
      };
      input.on("keypress", onKey);
    });
  } finally {
    input.setRawMode(wasRaw);
    input.pause();
    output.write("\r\x1b[J" + (confirmed ? accent(label) + "  " + choices[current] + "\n" : ""));
  }
}
