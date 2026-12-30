/** Additional native sizes and appearances beyond the distributed gallery. */
import { parseArgs } from "node:util";
import { capture, devices, verifiedImage } from "./captures.mjs";

const { values } = parseArgs({
  options: { themes: { type: "boolean" }, "from-captures": { type: "boolean" } },
});
for (const size of values.themes ? ["light", "dark-narrow"] : ["dark-laptop"]) {
  if (!values["from-captures"]) capture(size);
  for (const id of devices) verifiedImage(id, size);
  console.log(`${devices.length} native panels · ${size} · controls, sections, scroll range and analyzer signal`);
}
