import { note, type Hit } from "../shared.js";

// EDM kit: short snare 38 and rim click 37.
const SNARE = 38,
  STICK = 37;

/** The second four bars of each lift: the side stick and one ghost stroke join the half-time groove. */
export function liftDetail(pos: number): { stick: Hit[]; ghost: Hit[] } {
  if (pos < 4 || pos > 7) return { stick: [], ghost: [] };
  const turn = pos === 7;
  return {
    stick: (turn ? [1.25] : [1.25, 3.25]).map((t, i) => note(STICK, t + 0.006, 0.08, i ? 0.44 : 0.36)),
    ghost: pos === 5 || pos === 6 ? [note(SNARE, 3.75, 0.06, 0.26)] : [],
  };
}
