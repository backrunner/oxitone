import type { DrumkitOptions, DrumPadRole, MultisamplerOptions } from "@oxitone/protocol";

export type PianoSoundpackId =
  | "salamander-grand"
  | "steinway-grand"
  | "living-room-upright"
  | "studio-upright"
  | "una-corda-soft"
  | "felt-piano"
  | "vintage-upright"
  | "fm-electric-piano";

export type OrchestralSoundpackId =
  | "violin-section-sustain"
  | "violin-section-pizzicato"
  | "solo-violin"
  | "viola-section-sustain"
  | "viola-section-pizzicato"
  | "cello-section-sustain"
  | "cello-section-pizzicato"
  | "concert-harp"
  | "flute"
  | "clarinet"
  | "oboe"
  | "bassoon"
  | "tenor-saxophone"
  | "french-horn"
  | "trumpet"
  | "trombone"
  | "tuba";

export type BandAndMalletSoundpackId =
  | "classical-guitar"
  | "clean-electric-guitar"
  | "jazz-electric-guitar"
  | "ukulele"
  | "kalimba"
  | "finger-electric-bass"
  | "picked-electric-bass"
  | "contrabass-sustain"
  | "contrabass-pizzicato"
  | "harpsichord"
  | "pipe-organ"
  | "vibraphone"
  | "marimba"
  | "xylophone"
  | "glockenspiel"
  | "timpani"
  | "tubular-bells";

export type DrumKitSoundpackId =
  | "studio-jazz-kit"
  | "lofi-acoustic-kit"
  | "vintage-rock-kit"
  | "brush-indie-kit"
  | "analog-808-kit"
  | "synth-electro-kit"
  | "world-percussion-kit";

export type SoundpackId = PianoSoundpackId | OrchestralSoundpackId | BandAndMalletSoundpackId | DrumKitSoundpackId;
export type AssetPackId = Exclude<SoundpackId, "felt-piano">;
export type SoundpackCategory =
  | "piano"
  | "keys"
  | "guitar"
  | "bass"
  | "strings"
  | "plucked"
  | "woodwinds"
  | "brass"
  | "mallets"
  | "percussion"
  | "drums";
export type SoundpackLicense = "CC0-1.0" | "CC-BY-3.0";

export type PianoStyle =
  | PianoSoundpackId
  | "grand"
  | "concert-grand"
  | "salamander"
  | "upright"
  | "soft"
  | "una-corda"
  | "felt"
  | "vintage"
  | "honky-tonk"
  | "electric"
  | "fm";

export type GuitarStyle =
  "classical" | "clean" | "jazz" | "classical-guitar" | "clean-electric-guitar" | "jazz-electric-guitar";
export type BassStyle =
  "finger" | "picked" | "finger-electric-bass" | "picked-electric-bass" | "contrabass-sustain" | "contrabass-pizzicato";
export type PluckedStyle = "harp" | "concert-harp" | "ukulele" | "kalimba";
export type KeysStyle = "harpsichord" | "pipe-organ" | "organ";
export type StringsStyle =
  | "violin-sustain"
  | "violin-pizzicato"
  | "solo-violin"
  | "viola-sustain"
  | "viola-pizzicato"
  | "cello-sustain"
  | "cello-pizzicato";
export type WoodwindStyle = "flute" | "clarinet" | "oboe" | "bassoon" | "saxophone" | "tenor-saxophone";
export type BrassStyle = "french-horn" | "trumpet" | "trombone" | "tuba";
export type MalletStyle = "vibraphone" | "marimba" | "xylophone" | "glockenspiel";
export type PercussionStyle = "timpani" | "tubular-bells" | "bells";
export type DrumKitStyle =
  | DrumKitSoundpackId
  | "studio"
  | "jazz"
  | "acoustic"
  | "lofi"
  | "rock"
  | "vintage"
  | "brush"
  | "indie"
  | "808"
  | "analog"
  | "synth"
  | "electro"
  | "world"
  | "latin";

export interface SoundpackFileSpec {
  readonly file: string;
  readonly remotePath: string;
  readonly bytes: number;
  readonly sha256: string;
  readonly format: "wav" | "flac";
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frames: string;
  readonly normalizePeakDb?: number;
}

export interface SoundpackRegionSpec {
  readonly file: string;
  readonly rootKey: number;
  readonly keyRange: readonly [number, number];
  readonly velocityRange: readonly [number, number];
  readonly gain: number;
  readonly role?: DrumPadRole;
  readonly pan?: number;
  readonly tuneSemitones?: number;
  readonly chokeGroup?: number;
}

export interface SoundpackManifest {
  readonly id: SoundpackId;
  readonly assetPackId: AssetPackId;
  readonly name: string;
  readonly category: SoundpackCategory;
  readonly engine?: "multisampler" | "drumkit";
  readonly license: SoundpackLicense;
  readonly licenseUrl: string;
  readonly sourceRepo: string;
  readonly commit: string;
  readonly credit: string;
  readonly keyRange: readonly [number, number];
  readonly defaults: MultisamplerOptions;
  readonly drumDefaults?: DrumkitOptions;
  readonly channelLevel?: number;
  readonly files: readonly SoundpackFileSpec[];
  readonly regions: readonly SoundpackRegionSpec[];
}

export interface SoundpackSummary {
  readonly id: SoundpackId;
  readonly assetPackId: AssetPackId;
  readonly name: string;
  readonly category: SoundpackCategory;
  readonly license: SoundpackLicense;
  readonly keyRange: readonly [number, number];
  readonly fileCount: number;
  readonly regionCount: number;
  readonly totalBytes: number;
  readonly installed: boolean;
  readonly cacheDir: string;
  readonly sourceRepo: string;
  readonly commit: string;
  readonly credit: string;
}

export interface SoundpackVerification {
  readonly id: SoundpackId;
  readonly assetPackId: AssetPackId;
  readonly cacheDir: string;
  readonly ok: boolean;
  readonly verifiedFiles: number;
  readonly missingFiles: readonly string[];
  readonly mismatchedFiles: readonly string[];
}

export interface PrepareSoundpackOptions {
  cacheDir?: string;
  concurrency?: number;
  timeoutMs?: number;
  baseUrl?: string;
  seedDirs?: readonly string[];
  signal?: AbortSignal;
}

export interface PreparedSoundpackReport {
  readonly id: SoundpackId;
  readonly assetPackId: AssetPackId;
  readonly cacheDir: string;
  readonly packDir: string;
  readonly license: SoundpackLicense;
  readonly totalFiles: number;
  readonly downloadedFiles: number;
  readonly reusedFiles: number;
  readonly seededFiles: number;
  readonly downloadedBytes: number;
  readonly creditsPath: string;
}

export interface SoundpackInstrumentOptions extends MultisamplerOptions {
  cacheDir?: string;
  keyRange?: readonly [number, number];
  verifyOnDisk?: boolean;
}

export interface DrumKitInstrumentOptions extends DrumkitOptions {
  cacheDir?: string;
  keyRange?: readonly [number, number];
  verifyOnDisk?: boolean;
}

export interface AddSoundpackChannelOptions extends Omit<SoundpackInstrumentOptions, "level" | "pan"> {
  name?: string;
  level?: number;
  pan?: number;
  mixerChannelId?: string;
  effectChain?: readonly import("@oxitone/core").EffectRef[];
}

export interface AddDrumChannelOptions extends Omit<DrumKitInstrumentOptions, "level" | "pan"> {
  name?: string;
  level?: number;
  pan?: number;
  mixerChannelId?: string;
  effectChain?: readonly import("@oxitone/core").EffectRef[];
}
