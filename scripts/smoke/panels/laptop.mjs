import { capture, devices, verifiedImage } from "./captures.mjs";

const size = "dark-laptop";
if (!process.argv.includes("--from-captures")) capture(size);
for (const id of devices) verifiedImage(id, size);
console.log(
  `${devices.length} native panels at 1060 × 720 · checked controls, sections, scroll range and analyzer signal`,
);
