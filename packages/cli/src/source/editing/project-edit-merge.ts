import { Pattern } from "@oxitone/core";
import { beatToWire, canonicalEncode, type ArrangementEdit, type NoteEdit, type ProjectEdit } from "@oxitone/protocol";

function sameWireBeat(a: number, b: number): boolean {
  return canonicalEncode(beatToWire(a)) === canonicalEncode(beatToWire(b));
}

function mergePureNoteSets(previous: readonly NoteEdit[], next: readonly NoteEdit[]): NoteEdit[] | undefined {
  const all = [...previous, ...next];
  if (!all.every((op) => "set" in op && op.expect === undefined)) return undefined;
  const shapes = new Set(all.flatMap((op) => ("select" in op ? [Object.keys(op.select).sort().join(",")] : [])));
  if (shapes.size > 1) return undefined;
  const merged: NoteEdit[] = [];
  const bySelector = new Map<string, Extract<NoteEdit, { set: unknown }>>();
  for (const op of all) {
    if (!("set" in op)) continue;
    const key = canonicalEncode(op.select);
    const prior = bySelector.get(key);
    const defined = Object.fromEntries(Object.entries(op.set).filter(([, value]) => value !== undefined));
    if (prior) prior.set = { ...prior.set, ...defined };
    else {
      const copy: Extract<NoteEdit, { set: unknown }> = { select: op.select, set: defined };
      merged.push(copy);
      bySelector.set(key, copy);
    }
  }
  return merged;
}

/** Coalesce consecutive literal Project.configure / Project.arrange edits targeting the same entity. */
export function mergeProjectEdit(
  previous: ProjectEdit | ArrangementEdit,
  next: ProjectEdit | ArrangementEdit,
): ProjectEdit | ArrangementEdit | undefined {
  if ("action" in previous && "action" in next) {
    return ["resize", "fitSample", "enable"].includes(previous.action) &&
      previous.action === next.action &&
      "clip" in previous &&
      "clip" in next &&
      previous.kind === next.kind &&
      previous.resource === next.resource &&
      previous.clip === next.clip
      ? next
      : undefined;
  }
  if ("action" in previous || "action" in next) return undefined;
  if (previous.kind === "tempo" && next.kind === "tempo") return next;
  if (
    (previous.kind === "channel" || previous.kind === "bus") &&
    previous.kind === next.kind &&
    previous.index === next.index
  ) {
    return { ...next, values: { ...previous.values, ...next.values } };
  }
  if (previous.kind === "track" && next.kind === "track" && previous.index === next.index) {
    return {
      ...next,
      enabled: next.enabled ?? previous.enabled,
      mute: next.mute ?? previous.mute,
      solo: next.solo ?? previous.solo,
    };
  }
  if (
    previous.kind === "effectOrder" &&
    next.kind === "effectOrder" &&
    previous.owner === next.owner &&
    previous.index === next.index &&
    previous.order.length === next.order.length
  ) {
    return { ...next, order: next.order.map((index) => previous.order[index]!) };
  }
  if (
    previous.kind === "pluginParameters" &&
    next.kind === "pluginParameters" &&
    previous.owner === next.owner &&
    previous.index === next.index &&
    previous.slot === next.slot
  ) {
    const parameters = next.replaceParameters
      ? next.parameters
      : previous.parameters || next.parameters
        ? { ...previous.parameters, ...next.parameters }
        : undefined;
    const host = previous.host || next.host ? { ...previous.host, ...next.host } : undefined;
    const state = next.state !== undefined ? next.state : previous.state;
    const replaceParameters = next.replaceParameters || previous.replaceParameters ? true : undefined;
    return {
      kind: "pluginParameters",
      owner: next.owner,
      index: next.index,
      ...(next.slot === undefined ? {} : { slot: next.slot }),
      ...(parameters ? { parameters } : {}),
      ...(replaceParameters ? { replaceParameters } : {}),
      ...(host ? { host } : {}),
      ...(state !== undefined ? { state } : {}),
    };
  }
  if (
    previous.kind === "automationRange" &&
    next.kind === "automationRange" &&
    previous.index === next.index &&
    previous.clip === undefined &&
    next.clip === undefined &&
    !previous.edit.fadeBeats &&
    !next.edit.fadeBeats &&
    sameWireBeat(previous.edit.start, next.edit.start) &&
    sameWireBeat(previous.edit.end, next.edit.end)
  ) {
    return next;
  }
  if (
    previous.kind === "busSend" &&
    next.kind === "busSend" &&
    previous.index === next.index &&
    previous.destinationIndex === next.destinationIndex
  ) {
    return {
      ...next,
      ...(next.preFader === undefined && previous.preFader !== undefined ? { preFader: previous.preFader } : {}),
      ...(next.sidechain === undefined && previous.sidechain !== undefined ? { sidechain: previous.sidechain } : {}),
    };
  }
  if (
    (previous.kind === "busMasterSend" ||
      previous.kind === "trackChannels" ||
      previous.kind === "trackTempo" ||
      previous.kind === "renameTrack" ||
      previous.kind === "renameChannel" ||
      previous.kind === "renameBus") &&
    previous.kind === next.kind &&
    previous.index === next.index
  ) {
    return next;
  }
  if (previous.kind === "channelRoute" && next.kind === "channelRoute" && previous.index === next.index) {
    return {
      kind: "channelRoute",
      index: next.index,
      ...(next.mixerChannelIndex !== undefined
        ? { mixerChannelIndex: next.mixerChannelIndex }
        : previous.mixerChannelIndex !== undefined
          ? { mixerChannelIndex: previous.mixerChannelIndex }
          : {}),
      ...(next.swing !== undefined
        ? { swing: next.swing }
        : previous.swing !== undefined
          ? { swing: previous.swing }
          : {}),
    };
  }
  if (
    (previous.kind === "tempoMap" || previous.kind === "timeSignatureMap" || previous.kind === "markers") &&
    previous.kind === next.kind
  ) {
    return next;
  }
  if (previous.kind === "patternClip" && next.kind === "patternClip" && previous.clip === next.clip) {
    const loopCount =
      next.lastBeat !== undefined && next.lastBeat !== null
        ? undefined
        : next.loopCount !== undefined
          ? next.loopCount
          : previous.loopCount;
    const lastBeat =
      next.loopCount !== undefined && next.loopCount !== null
        ? undefined
        : next.lastBeat !== undefined
          ? next.lastBeat
          : previous.lastBeat;
    return {
      kind: "patternClip",
      clip: next.clip,
      ...(next.transpose !== undefined
        ? { transpose: next.transpose }
        : previous.transpose !== undefined
          ? { transpose: previous.transpose }
          : {}),
      ...(next.velocityScale !== undefined
        ? { velocityScale: next.velocityScale }
        : previous.velocityScale !== undefined
          ? { velocityScale: previous.velocityScale }
          : {}),
      ...(next.probability !== undefined
        ? { probability: next.probability }
        : previous.probability !== undefined
          ? { probability: previous.probability }
          : {}),
      ...(next.sourceSeed !== undefined
        ? { sourceSeed: next.sourceSeed }
        : previous.sourceSeed !== undefined
          ? { sourceSeed: previous.sourceSeed }
          : {}),
      ...(next.sourceOffsetBeats !== undefined
        ? { sourceOffsetBeats: next.sourceOffsetBeats }
        : previous.sourceOffsetBeats !== undefined
          ? { sourceOffsetBeats: previous.sourceOffsetBeats }
          : {}),
      ...(loopCount !== undefined ? { loopCount } : {}),
      ...(lastBeat !== undefined ? { lastBeat } : {}),
    };
  }
  if (previous.kind === "sampleClip" && next.kind === "sampleClip" && previous.clip === next.clip) {
    return {
      kind: "sampleClip",
      clip: next.clip,
      ...(next.gain !== undefined ? { gain: next.gain } : previous.gain !== undefined ? { gain: previous.gain } : {}),
      ...(next.pan !== undefined ? { pan: next.pan } : previous.pan !== undefined ? { pan: previous.pan } : {}),
      ...(next.rate !== undefined ? { rate: next.rate } : previous.rate !== undefined ? { rate: previous.rate } : {}),
      ...(next.tempoSync !== undefined
        ? { tempoSync: next.tempoSync }
        : previous.tempoSync !== undefined
          ? { tempoSync: previous.tempoSync }
          : {}),
      ...(next.sourceOffsetBeats !== undefined
        ? { sourceOffsetBeats: next.sourceOffsetBeats }
        : previous.sourceOffsetBeats !== undefined
          ? { sourceOffsetBeats: previous.sourceOffsetBeats }
          : {}),
    };
  }
  if (
    previous.kind === "patternNotes" &&
    next.kind === "patternNotes" &&
    previous.index === next.index &&
    previous.clip === undefined &&
    next.clip === undefined
  ) {
    const operations = mergePureNoteSets(previous.operations, next.operations);
    if (!operations) return undefined;
    const lengthBeats = next.lengthBeats ?? previous.lengthBeats;
    return {
      kind: "patternNotes",
      index: next.index,
      operations,
      ...(lengthBeats === undefined ? {} : { lengthBeats }),
    };
  }
  if (
    previous.kind === "patternLiteral" &&
    next.kind === "patternLiteral" &&
    previous.index === next.index &&
    previous.clip === undefined &&
    next.clip === undefined
  ) {
    return next;
  }
  if (
    previous.kind === "patternLiteral" &&
    next.kind === "patternNotes" &&
    previous.index === next.index &&
    previous.clip === undefined &&
    next.clip === undefined
  ) {
    const base = new Pattern({
      lengthBeats: previous.lengthBeats,
      ...(previous.name === undefined ? {} : { name: previous.name }),
      notes: previous.notes.map((note) => ({
        pitch: note.pitch,
        start: note.start,
        duration: note.duration,
        velocity: note.velocity,
        ...(note.offVelocity === undefined ? {} : { offVelocity: note.offVelocity }),
        ...(note.chance === undefined ? {} : { chance: note.chance }),
        ...(note.voice === undefined ? {} : { voice: note.voice }),
        ...(note.tags === undefined ? {} : { tags: note.tags }),
      })),
    });
    const edited = base.edit(next.operations, next.lengthBeats === undefined ? {} : { lengthBeats: next.lengthBeats });
    return {
      kind: "patternLiteral",
      index: previous.index,
      lengthBeats: edited.lengthBeats,
      ...(edited.name === undefined ? {} : { name: edited.name }),
      notes: edited.notes.map((note) => ({
        pitch: note.pitch,
        start: note.start,
        duration: note.duration,
        velocity: note.velocity,
        ...(note.offVelocity === undefined ? {} : { offVelocity: note.offVelocity }),
        ...(note.chance === undefined ? {} : { chance: note.chance }),
        ...(note.voice === undefined ? {} : { voice: note.voice }),
        ...(note.tags === undefined ? {} : { tags: [...note.tags] }),
      })),
    };
  }
  return undefined;
}
