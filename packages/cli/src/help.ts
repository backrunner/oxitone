export const help = `Oxitone   •   TypeScript music production

Usage: oxitone <command> [options]

Start a song
  init [directory|song.oxi]    Create an editable folder or a single-file song
  daw <project>                Open the editor
  preview <project>            Watch a song without editing
  build <project> [-o file]    Bundle a song as an ES module

Import and export
  pack <dir> [-o song.oxi]     Compress a TypeScript project and its assets
  unpack <song.oxi> [-o dir]   Restore a project in a new directory
  import <input> -o <dir>      Import an FL Studio project or ZIP
  render <input> <audio>       Render WAV, FLAC, MP3, OGG, M4A or AAC
  export-midi <input> <mid>    Export a MIDI file
  inspect <input> <dir>        Analyze audio offline

Manage
  project check|upgrade        Check compatibility or upgrade a project
  oxp                          Create, pack, install or verify plugins
  soundpacks                   List, install or verify sample packs
  doctor [--project path]      Check the installation
  upgrade [--check]            Check for or install an update
  -v, --version                Show the installed version

Try  oxitone init my-song
     oxitone render my-song/src/song.ts song.wav`;

const commandUsage = new Map([
  ["pack", "pack <directory> [-o song.oxi]\n  Includes project files and assets. Review the directory before sharing."],
  ["unpack", "unpack <song.oxi> [-o directory]\n  Extract without executing code. Only run trusted projects."],
  [
    "render",
    "render <entry.ts|song.oxi|snapshot.json|portable-dir> <audio>\n  --format wav|flac|mp3|ogg|m4a|aac   --sample-rate Hz   --bit-depth 16|24|float32\n  --dither tpdf|none   --bitrate-kbps N   --quality N   --compression-level N\n  --resample-quality 64-sinc|256-sinc|512-sinc   --tail-seconds N\n  --stems none|mixer-channels|tracks   --metronome",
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
