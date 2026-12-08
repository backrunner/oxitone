export type PianoSoundpackId =
  | "salamander-grand"
  | "steinway-grand"
  | "pop-grand"
  | "concert-hall-grand"
  | "kawai-grand"
  | "cp80-electric-grand"
  | "rhodes-stage"
  | "wurlitzer-ep200"
  | "pianet-t"
  | "tx81z-piano"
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
  | "soprano-saxophone"
  | "alto-saxophone"
  | "tenor-saxophone"
  | "baritone-saxophone"
  | "french-horn"
  | "trumpet"
  | "trombone"
  | "tuba";

export type BandAndMalletSoundpackId =
  | "classical-guitar"
  | "clean-electric-guitar"
  | "jazz-electric-guitar"
  | "overdrive-guitar"
  | "distortion-guitar"
  | "steel-guitar"
  | "ukulele"
  | "kalimba"
  | "finger-electric-bass"
  | "picked-electric-bass"
  | "lately-bass"
  | "jazz-bass"
  | "growl-bass"
  | "electric-upright-bass"
  | "contrabass-sustain"
  | "contrabass-pizzicato"
  | "harpsichord"
  | "pipe-organ"
  | "clavinet"
  | "celesta"
  | "vibraphone"
  | "marimba"
  | "xylophone"
  | "glockenspiel"
  | "timpani"
  | "tubular-bells";

export type WorldSoundpackId = "handpan" | "accordion" | "dan-tranh" | "harmonica" | "balafon" | "wine-glasses";

export type SynthSoundpackId = "analog-brass" | "string-machine" | "synth-choir" | "sweep-pad";

export type DrumKitSoundpackId =
  | "studio-jazz-kit"
  | "lofi-acoustic-kit"
  | "vintage-rock-kit"
  | "modern-rock-kit"
  | "brush-indie-kit"
  | "analog-808-kit"
  | "synth-electro-kit"
  | "world-percussion-kit"
  | "modern-edm-kit";

export type SoundpackId =
  | PianoSoundpackId
  | OrchestralSoundpackId
  | BandAndMalletSoundpackId
  | WorldSoundpackId
  | SynthSoundpackId
  | DrumKitSoundpackId;
export type AssetPackId = Exclude<SoundpackId, "felt-piano">;

export type PianoStyle =
  | PianoSoundpackId
  | "grand"
  | "concert-grand"
  | "salamander"
  | "pop"
  | "edm"
  | "house"
  | "bright"
  | "headroom"
  | "hall"
  | "concert-hall"
  | "decca"
  | "kawai"
  | "stage"
  | "cp80"
  | "electric-grand"
  | "rhodes"
  | "tine"
  | "stage-73"
  | "wurlitzer"
  | "wurli"
  | "reed"
  | "pianet"
  | "tx81z"
  | "rave"
  | "upright"
  | "soft"
  | "una-corda"
  | "felt"
  | "vintage"
  | "honky-tonk"
  | "electric"
  | "fm";

export type GuitarStyle =
  | "classical"
  | "clean"
  | "jazz"
  | "overdrive"
  | "distortion"
  | "steel"
  | "acoustic"
  | "classical-guitar"
  | "clean-electric-guitar"
  | "jazz-electric-guitar"
  | "overdrive-guitar"
  | "distortion-guitar"
  | "steel-guitar";

export type BassStyle =
  | "finger"
  | "picked"
  | "lately"
  | "house"
  | "jazz"
  | "growl"
  | "upright"
  | "electric-upright"
  | "eub"
  | "finger-electric-bass"
  | "picked-electric-bass"
  | "lately-bass"
  | "jazz-bass"
  | "growl-bass"
  | "electric-upright-bass"
  | "contrabass-sustain"
  | "contrabass-pizzicato";

export type PluckedStyle = "harp" | "concert-harp" | "ukulele" | "kalimba" | "dan-tranh" | "zither";
export type KeysStyle = "harpsichord" | "pipe-organ" | "organ" | "accordion" | "clavinet" | "clav" | "celesta";
export type StringsStyle =
  | "violin-sustain"
  | "violin-pizzicato"
  | "solo-violin"
  | "viola-sustain"
  | "viola-pizzicato"
  | "cello-sustain"
  | "cello-pizzicato";

export type WoodwindStyle =
  | "flute"
  | "clarinet"
  | "oboe"
  | "bassoon"
  | "saxophone"
  | "soprano-saxophone"
  | "alto-saxophone"
  | "tenor-saxophone"
  | "baritone-saxophone"
  | "soprano-sax"
  | "alto-sax"
  | "tenor-sax"
  | "baritone-sax"
  | "harmonica";

export type BrassStyle = "french-horn" | "trumpet" | "trombone" | "tuba";
export type MalletStyle =
  "vibraphone" | "marimba" | "xylophone" | "glockenspiel" | "handpan" | "hang" | "balafon" | "wine-glasses" | "glass";
export type PercussionStyle = "timpani" | "tubular-bells" | "bells";
export type SynthStyle = SynthSoundpackId | "brass" | "polybrass" | "strings" | "choir" | "pad" | "sweep";

export type DrumKitStyle =
  | DrumKitSoundpackId
  | "studio"
  | "jazz"
  | "acoustic"
  | "lofi"
  | "rock"
  | "vintage"
  | "modern-rock"
  | "naked"
  | "brush"
  | "indie"
  | "808"
  | "analog"
  | "synth"
  | "electro"
  | "world"
  | "latin"
  | "edm"
  | "modern";
