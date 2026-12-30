import { pluginUiManifestSchema } from "@oxitone/protocol";
import drums from "../../../panels/circuit-drums.json" with { type: "json" };
import gain from "../../../panels/reference-gain.json" with { type: "json" };

/** Static imports are watched; editing these panels does not rebuild the audio graph. */
export const drumPanel = pluginUiManifestSchema.parse(drums);
export const gainPanel = pluginUiManifestSchema.parse(gain);
