import process from "node:process";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import {
  listSoundpacks,
  prepareSoundpacks,
  SOUNDPACK_IDS,
  verifySoundpack,
  type SoundpackCategory,
  type SoundpackId,
  type SoundpackLicense,
} from "@oxitone/soundpacks";

const CATEGORIES: readonly SoundpackCategory[] = [
  "piano",
  "keys",
  "guitar",
  "bass",
  "strings",
  "plucked",
  "woodwinds",
  "brass",
  "mallets",
  "percussion",
  "synth",
  "drums",
];
const LICENSES: readonly SoundpackLicense[] = ["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "Unlicense"];

function usage(): never {
  console.error(
    "Usage: oxitone soundpacks <list|install|verify> [id...|all] [--category <piano|keys|guitar|bass|strings|plucked|woodwinds|brass|mallets|percussion|synth|drums>] [--license <CC0-1.0|CC-BY-3.0|CC-BY-4.0|Unlicense>] [--cache-dir <dir>] [--concurrency <1..16>]",
  );
  process.exit(2);
}

function takeValue(argv: readonly string[], index: number, flag: string): string {
  const value = argv[index + 1];
  if (!value || value.startsWith("-")) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Missing value for ${flag}`);
  }
  return value;
}

function parseOptions(argv: readonly string[]) {
  const targets: string[] = [];
  let category: SoundpackCategory | undefined;
  let license: SoundpackLicense | undefined;
  let cacheDir: string | undefined;
  let concurrency: number | undefined;

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (arg === "--category") {
      const value = takeValue(argv, i, arg);
      if (!CATEGORIES.includes(value as SoundpackCategory)) {
        throw new OxitoneError(ErrorCode.InvalidProject, `Unknown soundpack category: ${value}`);
      }
      category = value as SoundpackCategory;
      i++;
    } else if (arg === "--license") {
      const value = takeValue(argv, i, arg);
      if (!LICENSES.includes(value as SoundpackLicense)) {
        throw new OxitoneError(ErrorCode.InvalidProject, `Unsupported soundpack license filter: ${value}`);
      }
      license = value as SoundpackLicense;
      i++;
    } else if (arg === "--cache-dir") {
      cacheDir = takeValue(argv, i, arg);
      i++;
    } else if (arg === "--concurrency") {
      const parsed = Number(takeValue(argv, i, arg));
      if (!Number.isInteger(parsed) || parsed < 1 || parsed > 16) {
        throw new OxitoneError(ErrorCode.InvalidProject, "concurrency must be an integer between 1 and 16");
      }
      concurrency = parsed;
      i++;
    } else if (arg.startsWith("-")) {
      usage();
    } else {
      targets.push(arg);
    }
  }
  return { targets, category, license, cacheDir, concurrency };
}

function resolveIds(
  targets: readonly string[],
  category: SoundpackCategory | undefined,
  license: SoundpackLicense | undefined,
  cacheDir: string | undefined,
): SoundpackId[] {
  if (targets.length === 0 || (targets.length === 1 && targets[0] === "all")) {
    return listSoundpacks({
      ...(category === undefined ? {} : { category }),
      ...(license === undefined ? {} : { license }),
      ...(cacheDir === undefined ? {} : { cacheDir }),
    }).map((item) => item.id);
  }
  if (targets.includes("all")) {
    throw new OxitoneError(ErrorCode.InvalidProject, "'all' cannot be combined with explicit soundpack IDs");
  }
  const seen = new Set<SoundpackId>();
  const resolved: SoundpackId[] = [];
  for (const target of targets) {
    if (!SOUNDPACK_IDS.includes(target as SoundpackId)) {
      throw new OxitoneError(ErrorCode.InvalidProject, `Unknown soundpack: ${target}`);
    }
    const id = target as SoundpackId;
    if (!seen.has(id)) {
      seen.add(id);
      resolved.push(id);
    }
  }
  return resolved;
}

/** Execute `oxitone soundpacks <list|install|verify>` CLI subcommands. */
export async function runSoundpacksCommand(argv: readonly string[]): Promise<void> {
  const [subcommand, ...rest] = argv;
  if (!subcommand || subcommand === "--help" || subcommand === "-h") {
    if (subcommand === "--help" || subcommand === "-h") {
      console.log(
        "Oxitone soundpacks: list | install [id...|all] | verify [id...|all] [--category <cat>] [--license <spdx>] [--cache-dir <dir>] [--concurrency <n>]",
      );
      return;
    }
    usage();
  }

  const { targets, category, license, cacheDir, concurrency } = parseOptions(rest);

  if (subcommand === "list") {
    if (targets.length > 0 || concurrency !== undefined) usage();
    const entries = listSoundpacks({
      ...(category === undefined ? {} : { category }),
      ...(license === undefined ? {} : { license }),
      ...(cacheDir === undefined ? {} : { cacheDir }),
    });
    console.log(JSON.stringify(entries, null, 2));
    return;
  }

  const ids = resolveIds(targets, category, license, cacheDir);

  if (subcommand === "install") {
    const reports = await prepareSoundpacks(ids, {
      ...(cacheDir === undefined ? {} : { cacheDir }),
      ...(concurrency === undefined ? {} : { concurrency }),
    });
    console.log(JSON.stringify(reports, null, 2));
    return;
  }

  if (subcommand === "verify") {
    if (concurrency !== undefined) usage();
    const results = ids.map((id) => verifySoundpack(id, cacheDir === undefined ? {} : { cacheDir }));
    const ok = results.every((r) => r.ok);
    console.log(JSON.stringify({ ok, results }, null, 2));
    if (!ok) process.exitCode = 1;
    return;
  }

  usage();
}
