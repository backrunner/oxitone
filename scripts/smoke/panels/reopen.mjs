/** Evaluate the saved source independently of the document bridge and the viewer's projection. */
import assert from "node:assert/strict";

export async function panelSnapshot(ProjectDocument, entry) {
  const project = await ProjectDocument.open({ entry });
  try {
    return project.frame.snapshot;
  } finally {
    project.close();
  }
}

export function checkMappedBank({ channels, samples }, name) {
  const { resources } = channels[0].instrument;
  const key = name === "drumkit" ? "pad_0" : "region_23";
  assert.equal(Object.keys(resources).length, 24);
  assert.equal(resources[key], samples[0].id);
  assert.equal(Object.values(resources).filter((id) => id === samples[0].id).length, 1);
}

export function checkSavedParameters(before, after, { name, ids, kind }) {
  const device = (channel) => (kind === "instrument" ? channel.instrument : channel.effectChain[0]);
  const original = device(before.channels[0]);
  const edited = device(after.channels[0]);
  assert.equal(edited.pluginId, original.pluginId);
  for (const id of ids) {
    assert(Number.isFinite(edited.parameters[id]), `Missing ${name}.${id} after reopening`);
    assert.notEqual(edited.parameters[id], original.parameters[id], `Unchanged ${name}.${id} after editing`);
  }
  // Comparing the two output values alone would accept a change to the wrong instance.
  assert.deepEqual(device(after.channels[1]), device(before.channels[1]), `Also edited the second ${name}`);
}

export function checkSavedSynth({ channels: [first, second] }) {
  const parameters = first.instrument.parameters;
  assert.equal(parameters["oscA.wavetable"], 4);
  assert.equal(parameters["oscA.bank"], 2);
  assert(Math.abs(parameters["oscA.position"] - 0.2) <= 0.001);
  assert.equal(second.instrument.parameters["oscA.bank"] ?? 0, 0);
  assert.equal(second.instrument.parameters["oscA.position"] ?? 0, 0);
}

export function checkSavedFilter({ channels: [first, second] }) {
  const edited = first.effectChain[0];
  assert(edited.parameters.cutoffHz > 1000);
  assert.equal(edited.mix, 0.7);
  assert.equal(edited.bypass, true);
  assert.equal(second.effectChain[0].parameters.cutoffHz, 1000);
}
