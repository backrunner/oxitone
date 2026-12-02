import type { Project } from "@oxitone/core";
import { ErrorCode, OxitoneError, type InstrumentRef } from "@oxitone/protocol";
import { soundpackInstrument } from "./instrument.js";
import type {
  BassStyle,
  BrassStyle,
  GuitarStyle,
  KeysStyle,
  MalletStyle,
  PercussionStyle,
  PluckedStyle,
  SoundpackId,
  SoundpackInstrumentOptions,
  StringsStyle,
  WoodwindStyle,
} from "./types.js";

const GUITAR_STYLES: Readonly<Record<GuitarStyle, SoundpackId>> = {
  classical: "classical-guitar",
  "classical-guitar": "classical-guitar",
  clean: "clean-electric-guitar",
  "clean-electric-guitar": "clean-electric-guitar",
  jazz: "jazz-electric-guitar",
  "jazz-electric-guitar": "jazz-electric-guitar",
};

const BASS_STYLES: Readonly<Record<BassStyle, SoundpackId>> = {
  finger: "finger-electric-bass",
  "finger-electric-bass": "finger-electric-bass",
  picked: "picked-electric-bass",
  "picked-electric-bass": "picked-electric-bass",
  "contrabass-sustain": "contrabass-sustain",
  "contrabass-pizzicato": "contrabass-pizzicato",
};

const PLUCKED_STYLES: Readonly<Record<PluckedStyle, SoundpackId>> = {
  harp: "concert-harp",
  "concert-harp": "concert-harp",
  ukulele: "ukulele",
  kalimba: "kalimba",
};

const KEYS_STYLES: Readonly<Record<KeysStyle, SoundpackId>> = {
  harpsichord: "harpsichord",
  "pipe-organ": "pipe-organ",
  organ: "pipe-organ",
};

const STRINGS_STYLES: Readonly<Record<StringsStyle, SoundpackId>> = {
  "violin-sustain": "violin-section-sustain",
  "violin-pizzicato": "violin-section-pizzicato",
  "solo-violin": "solo-violin",
  "viola-sustain": "viola-section-sustain",
  "viola-pizzicato": "viola-section-pizzicato",
  "cello-sustain": "cello-section-sustain",
  "cello-pizzicato": "cello-section-pizzicato",
};

const WOODWIND_STYLES: Readonly<Record<WoodwindStyle, SoundpackId>> = {
  flute: "flute",
  clarinet: "clarinet",
  oboe: "oboe",
  bassoon: "bassoon",
  saxophone: "tenor-saxophone",
  "tenor-saxophone": "tenor-saxophone",
};

const BRASS_STYLES: Readonly<Record<BrassStyle, SoundpackId>> = {
  "french-horn": "french-horn",
  trumpet: "trumpet",
  trombone: "trombone",
  tuba: "tuba",
};

const MALLET_STYLES: Readonly<Record<MalletStyle, SoundpackId>> = {
  vibraphone: "vibraphone",
  marimba: "marimba",
  xylophone: "xylophone",
  glockenspiel: "glockenspiel",
};

const PERCUSSION_STYLES: Readonly<Record<PercussionStyle, SoundpackId>> = {
  timpani: "timpani",
  "tubular-bells": "tubular-bells",
  bells: "tubular-bells",
};

function resolveStyle<K extends string>(map: Readonly<Record<K, SoundpackId>>, style: K, family: string): SoundpackId {
  const id = map[style];
  if (!id) throw new OxitoneError(ErrorCode.InvalidProject, `unknown ${family} style: ${String(style)}`);
  return id;
}

/** Create a sampled orchestral or ensemble string `InstrumentRef`. */
export function strings(
  project: Project,
  style: StringsStyle,
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(STRINGS_STYLES, style, "strings"), options);
}

/** Create a sampled woodwind `InstrumentRef` (flute, clarinet, oboe, bassoon, or saxophone). */
export function woodwind(
  project: Project,
  style: WoodwindStyle,
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(WOODWIND_STYLES, style, "woodwind"), options);
}

/** Create a sampled brass `InstrumentRef` (french-horn, trumpet, trombone, or tuba). */
export function brass(project: Project, style: BrassStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(BRASS_STYLES, style, "brass"), options);
}

/** Create a sampled guitar `InstrumentRef` (classical, clean electric, or jazz). */
export function guitar(project: Project, style: GuitarStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(GUITAR_STYLES, style, "guitar"), options);
}

/** Create a sampled electric or orchestral bass `InstrumentRef`. */
export function bass(project: Project, style: BassStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(BASS_STYLES, style, "bass"), options);
}

/** Create a sampled plucked instrument `InstrumentRef` (harp, ukulele, or kalimba). */
export function plucked(
  project: Project,
  style: PluckedStyle,
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(PLUCKED_STYLES, style, "plucked"), options);
}

/** Create a sampled harpsichord or pipe organ `InstrumentRef`. */
export function keys(project: Project, style: KeysStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(KEYS_STYLES, style, "keys"), options);
}

/** Create a sampled mallet percussion `InstrumentRef` (vibraphone, marimba, xylophone, glockenspiel). */
export function mallet(project: Project, style: MalletStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(MALLET_STYLES, style, "mallet"), options);
}

/** Create a sampled pitched percussion `InstrumentRef` (timpani or tubular-bells). */
export function percussion(
  project: Project,
  style: PercussionStyle,
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(PERCUSSION_STYLES, style, "percussion"), options);
}

/** Create a sampled Concert Harp `InstrumentRef`. */
export function harp(project: Project, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, "concert-harp", options);
}
