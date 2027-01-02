export const help = `Oxitone   •   TypeScript music production

Usage: oxitone <command> [options]

Start a song
  create [path]                Start a song with a guided setup or a path
  init [directory|song.oxi]    Initialize an empty folder or a single-file song
  daw <project>                Open the editor
  preview <project>            Watch a song without editing
  build <project> [-o file]    Bundle a song as an ES module

Import and export
  pack <dir> [-o song.oxi]     Compress a TypeScript project and its assets
  unpack <song.oxi> [-o dir]   Restore a project in a new directory
  import <input> -o <dir>      Import an FL Studio project or ZIP
  render [input] [audio]       Render offline to WAV or a chosen audio format
  export-midi <input> <mid>    Export a MIDI file
  inspect <input> <dir>        Analyze audio offline

Manage
  project check|upgrade        Check compatibility or upgrade a project
  oxp                          Scan, install, update, pack or verify plugins
  soundpacks                   List, install or verify sample packs
  doctor [--project path]      Check the installation
  upgrade [--check]            Check for or install an update
  -v, --version                Show the installed version

Guided setup
  oxitone create

Quick start
  oxitone create my-song
  cd my-song
  oxitone render
  oxitone daw .`;

const commandUsage = new Map([
  [
    "create",
    `create [directory|song.oxi] [--template starter|empty] [--bpm N] [-y] [--json]
  Run without a path for guided setup. A path skips the prompts.
  --template   starter (4 editable notes) or empty (no tracks)
  --bpm        Set the tempo from 20 to 999 BPM
  -y, --yes    Use defaults (my-song, starter, 120 BPM)
  --json       Print a project summary without prompts. Supply a path or -y.
  No install needed. Use a new .oxi file or a new or empty directory.`,
  ],
  ["pack", "pack <directory> [-o song.oxi]\n  Includes project files and assets. Review the directory before sharing."],
  ["unpack", "unpack <song.oxi> [-o directory]\n  Extract without executing code. Only run trusted projects."],
  [
    "render",
    "render [entry.ts|song.oxi|snapshot.json|portable-dir] [audio]\n  Default: offline WAV. Omit input in a trusted project to use its entry.\n  Existing default outputs are kept. Name an output explicitly to replace it.\n  --format wav|flac|mp3|ogg|m4a|aac   --sample-rate Hz   --bit-depth 16|24|float32\n  --dither tpdf|none   --bitrate-kbps N   --quality N   --compression-level N\n  --resample-quality 64-sinc|256-sinc|512-sinc (default 256-sinc)   --tail-seconds N\n  --stems none|mixer-channels|tracks   --metronome\n  --track name|id   Mix down one track   --tap mixer-input|master (default mixer-input)",
  ],
  ["export-midi", "export-midi <entry.ts|song.oxi|snapshot.json|portable-dir> <output.mid>"],
  ["build", "build <directory|entry.ts> [-o project.mjs] [--watch]"],
  ["daw", "daw <directory|entry.ts|song.oxi> [--no-watch] [--viewer path] [--headless]\n  Open trusted code only."],
  [
    "preview",
    "preview <directory|entry.ts|song.oxi|project.mjs> [--no-watch] [--watch-path path] [--viewer path] [--headless]",
  ],
  ["doctor", "doctor [--project path]"],
]);

export function usageFor(command: string): string | undefined {
  const syntax = commandUsage.get(command);
  return syntax && "Usage: oxitone " + syntax;
}
