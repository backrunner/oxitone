import { fileURLToPath } from "node:url";

// Works from both src/ and dist/. Generated audio and libraries stay ignored.
export const outputRoot = fileURLToPath(new URL("../../../target/examples/after-the-horizon/", import.meta.url));
