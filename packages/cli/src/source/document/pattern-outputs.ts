import type { Pattern } from "@oxitone/core";
import type { PatternSite } from "@oxitone/protocol";

/** The projected note must also be usable as a request's expect/set without a JSON round trip. */
export function patternOutputs(pattern: Pattern): PatternSite["outputs"] {
  return pattern.outputs.map(({ note: { tags, ...note }, select }) => ({
    note: tags ? { ...note, tags: [...tags] } : note,
    select,
  }));
}
