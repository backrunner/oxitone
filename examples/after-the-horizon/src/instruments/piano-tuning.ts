/**
 * How sharp each recorded root of the Yamaha C3 sounds, in cents against A = 440 Hz. Measured on the
 * fundamental (the second partial below key 40) from 0.3 to 1.3 s after the key goes down, in all five
 * dynamics of both microphone pairs, and averaged over those ten recordings. Where the three strings
 * of a note are tuned a few cents apart (keys 72 and 75), the readings split between them and the mean
 * lies between the two. The piano is stretched like most grands: flat in the bass and up to 13 cents
 * sharp at the top. Against the synths, which play at A = 440 Hz, the song tunes every root back.
 */
export const PIANO_TUNING_CENTS: Readonly<Record<number, number>> = {
  36: -2,
  39: 6,
  42: 5,
  45: 3.5,
  48: -1,
  51: 6.5,
  54: 5,
  57: 4,
  60: 6.5,
  63: 5.5,
  66: 6.5,
  69: 6,
  72: 9.5,
  75: 9,
  78: 13,
  81: 8,
  84: 13,
};
