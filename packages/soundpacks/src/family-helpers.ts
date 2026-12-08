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
  SynthStyle,
  WoodwindStyle,
} from "./types.js";

const GUITAR_STYLES: Readonly<Record<GuitarStyle, SoundpackId>> = {
  classical: "classical-guitar",
  "classical-guitar": "classical-guitar",
  clean: "clean-electric-guitar",
  "clean-electric-guitar": "clean-electric-guitar",
  jazz: "jazz-electric-guitar",
  "jazz-electric-guitar": "jazz-electric-guitar",
  overdrive: "overdrive-guitar",
  "overdrive-guitar": "overdrive-guitar",
  distortion: "distortion-guitar",
  "distortion-guitar": "distortion-guitar",
  steel: "steel-guitar",
  acoustic: "steel-guitar",
  "steel-guitar": "steel-guitar",
};

const BASS_STYLES: Readonly<Record<BassStyle, SoundpackId>> = {
  finger: "finger-electric-bass",
  "finger-electric-bass": "finger-electric-bass",
  picked: "picked-electric-bass",
  "picked-electric-bass": "picked-electric-bass",
  lately: "lately-bass",
  house: "lately-bass",
  "lately-bass": "lately-bass",
  jazz: "jazz-bass",
  "jazz-bass": "jazz-bass",
  growl: "growl-bass",
  "growl-bass": "growl-bass",
  upright: "electric-upright-bass",
  "electric-upright": "electric-upright-bass",
  eub: "electric-upright-bass",
  "electric-upright-bass": "electric-upright-bass",
  "contrabass-sustain": "contrabass-sustain",
  "contrabass-pizzicato": "contrabass-pizzicato",
};

const PLUCKED_STYLES: Readonly<Record<PluckedStyle, SoundpackId>> = {
  harp: "concert-harp",
  "concert-harp": "concert-harp",
  ukulele: "ukulele",
  kalimba: "kalimba",
  "dan-tranh": "dan-tranh",
  zither: "dan-tranh",
};

const KEYS_STYLES: Readonly<Record<KeysStyle, SoundpackId>> = {
  harpsichord: "harpsichord",
  "pipe-organ": "pipe-organ",
  organ: "pipe-organ",
  accordion: "accordion",
  clavinet: "clavinet",
  clav: "clavinet",
  celesta: "celesta",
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
  "soprano-saxophone": "soprano-saxophone",
  "alto-saxophone": "alto-saxophone",
  "tenor-saxophone": "tenor-saxophone",
  "baritone-saxophone": "baritone-saxophone",
  "soprano-sax": "soprano-saxophone",
  "alto-sax": "alto-saxophone",
  "tenor-sax": "tenor-saxophone",
  "baritone-sax": "baritone-saxophone",
  harmonica: "harmonica",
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
  handpan: "handpan",
  hang: "handpan",
  balafon: "balafon",
  "wine-glasses": "wine-glasses",
  glass: "wine-glasses",
};

const PERCUSSION_STYLES: Readonly<Record<PercussionStyle, SoundpackId>> = {
  timpani: "timpani",
  "tubular-bells": "tubular-bells",
  bells: "tubular-bells",
};

const SYNTH_STYLES: Readonly<Record<SynthStyle, SoundpackId>> = {
  "analog-brass": "analog-brass",
  brass: "analog-brass",
  polybrass: "analog-brass",
  "string-machine": "string-machine",
  strings: "string-machine",
  "synth-choir": "synth-choir",
  choir: "synth-choir",
  "sweep-pad": "sweep-pad",
  pad: "sweep-pad",
  sweep: "sweep-pad",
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

/** Create a sampled woodwind `InstrumentRef` (flute, clarinet, oboe, bassoon, saxophones, or harmonica). */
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

/** Create a sampled guitar `InstrumentRef` (classical, steel acoustic, clean, jazz, overdrive, or distortion). */
export function guitar(project: Project, style: GuitarStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(GUITAR_STYLES, style, "guitar"), options);
}

/** Create a sampled electric, FM, upright, or orchestral bass `InstrumentRef`. */
export function bass(project: Project, style: BassStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(BASS_STYLES, style, "bass"), options);
}

/** Create a sampled plucked instrument `InstrumentRef` (harp, ukulele, kalimba, or dan-tranh). */
export function plucked(
  project: Project,
  style: PluckedStyle,
  options: SoundpackInstrumentOptions = {},
): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(PLUCKED_STYLES, style, "plucked"), options);
}

/** Create a sampled keyboard instrument `InstrumentRef` (harpsichord, pipe-organ, accordion, clavinet, or celesta). */
export function keys(project: Project, style: KeysStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(KEYS_STYLES, style, "keys"), options);
}

/** Create a sampled mallet instrument `InstrumentRef` (vibraphone, marimba, xylophone, glockenspiel, handpan, balafon, or wine-glasses). */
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

/** Create a sampled vintage analog synth or pad `InstrumentRef` (analog-brass, string-machine, synth-choir, or sweep-pad). */
export function synth(project: Project, style: SynthStyle, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, resolveStyle(SYNTH_STYLES, style, "synth"), options);
}

/** Create a sampled Concert Harp `InstrumentRef`. */
export function harp(project: Project, options: SoundpackInstrumentOptions = {}): InstrumentRef {
  return soundpackInstrument(project, "concert-harp", options);
}
