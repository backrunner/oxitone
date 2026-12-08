import type { DrumkitOptions, DrumPadRole, MultisamplerOptions } from "@oxitone/protocol";
import type { AssetPackId, SoundpackId } from "./style-types.js";

export type {
  AssetPackId,
  BandAndMalletSoundpackId,
  BassStyle,
  BrassStyle,
  DrumKitSoundpackId,
  DrumKitStyle,
  GuitarStyle,
  KeysStyle,
  MalletStyle,
  OrchestralSoundpackId,
  PercussionStyle,
  PianoSoundpackId,
  PianoStyle,
  PluckedStyle,
  SoundpackId,
  StringsStyle,
  SynthSoundpackId,
  SynthStyle,
  WoodwindStyle,
  WorldSoundpackId,
} from "./style-types.js";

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
  | "synth"
  | "drums";

export type SoundpackLicense = "CC0-1.0" | "CC-BY-3.0" | "CC-BY-4.0" | "Unlicense";

export interface SoundpackFileSpec {
  readonly file: string;
  readonly remotePath: string;
  readonly bytes: number;
  readonly sha256: string;
  readonly format: "wav" | "flac";
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frames: string;
  readonly startFrame?: string;
  readonly endFrame?: string;
  readonly removeDc?: boolean;
  readonly declip?: boolean;
  readonly fadeInFrames?: number;
  readonly fadeOutFrames?: number;
  readonly normalizePeakDb?: number;
}

export interface SoundpackRegionSpec {
  readonly file: string;
  readonly rootKey: number;
  readonly keyRange: readonly [number, number];
  readonly velocityRange: readonly [number, number];
  readonly gain: number;
  readonly tuneCents?: number;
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
