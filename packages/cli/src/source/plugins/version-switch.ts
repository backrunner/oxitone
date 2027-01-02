import type { Channel, MixerChannel } from "@oxitone/core";
import type { EffectRef, InstrumentRef, PluginCatalogEntry } from "@oxitone/protocol";

type Settings = Omit<EffectRef, "instanceId" | "pluginId" | "pluginVersion">;

/** The plugin currently held by an instrument slot, or by one position in an effect chain. */
export function pluginInSlot(
  owner: Channel | MixerChannel,
  kind: "instrument" | "effect",
  slot: number | undefined,
): EffectRef | InstrumentRef | undefined {
  const spec = owner.toSpec();
  if (kind === "instrument") return "instrument" in spec ? spec.instrument : undefined;
  if (slot === undefined) return undefined;
  const chain = "effectChain" in spec ? spec.effectChain : "inserts" in spec ? spec.inserts : undefined;
  return chain?.[slot];
}

/**
 * Settings kept when a slot changes to another version of the plugin it already holds.
 * Parameters the new version no longer declares, or no longer accepts, return to its defaults.
 */
export function carriedSettings(
  previous: EffectRef | InstrumentRef | undefined,
  next: Pick<PluginCatalogEntry, "pluginId" | "pluginVersion" | "parameters" | "source">,
): Settings {
  // A VST3 selection brings the state captured in its own editor.
  if (
    !previous ||
    next.source === "vst3" ||
    previous.pluginId !== next.pluginId ||
    previous.pluginVersion === next.pluginVersion
  )
    return { parameters: {} };
  const accepted = new Map(next.parameters.map((spec) => [spec.id, spec]));
  const parameters = Object.fromEntries(
    Object.entries(previous.parameters).filter(([id, value]) => {
      const spec = accepted.get(id);
      return spec && value >= spec.min && value <= spec.max;
    }),
  );
  return {
    parameters,
    ...(previous.resources ? { resources: previous.resources } : {}),
    ...(previous.state !== undefined ? { state: previous.state } : {}),
    ...("mix" in previous && previous.mix !== undefined ? { mix: previous.mix } : {}),
    ...("bypass" in previous && previous.bypass !== undefined ? { bypass: previous.bypass } : {}),
  };
}
