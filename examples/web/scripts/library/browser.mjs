const byId = (id) => document.getElementById(id);
const { packs, roles } = JSON.parse(byId("library").textContent);
const pack = byId("pack"),
  role = byId("role"),
  query = byId("query");
const play = byId("play"),
  fallback = document.querySelector("audio");
const genres = {
  lofi: "Lo-fi",
  dubstep: "Dubstep",
  brostep: "Brostep",
  house: "House",
  progressiveHouse: "Progressive house",
  futureHouse: "Future house",
  futureBass: "Future bass",
};
const accents = ["#ebaf78", "#5ed6c5", "#b4ed57", "#fa947c", "#ffd36d", "#83dbff", "#ffa2eb", "#9ebdff", "#c9bcff"];
const capitalize = (value) => value[0].toUpperCase() + value.slice(1);
let current,
  context,
  source,
  request = 0;

for (const p of packs) pack.add(new Option((p.genre ? genres[p.genre] + "  ·  " : "") + p.name, p.id));
role.add(new Option("All roles", ""));
for (const value of roles) role.add(new Option(capitalize(value), value));
if (!globalThis.AudioContext) {
  play.hidden = true;
  fallback.hidden = false;
}

function stop() {
  request++;
  if (source) {
    source.onended = null;
    source.stop();
    source.disconnect();
    source = null;
  }
  fallback.pause();
  play.textContent = "▶ Play";
  byId("failure").textContent = "";
}
play.addEventListener("click", async () => {
  if (source || play.dataset.loading === "true") {
    stop();
    play.dataset.loading = "false";
    return;
  }
  const run = ++request;
  const sound = current;
  play.dataset.loading = "true";
  play.textContent = "Loading…";
  try {
    context ??= new AudioContext();
    await context.resume();
    const bytes = Uint8Array.from(atob(sound.audio.split(",")[1]), (c) => c.charCodeAt(0));
    const buffer = await context.decodeAudioData(bytes.buffer);
    if (request !== run) return;
    source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.onended = () => {
      if (request === run) stop();
    };
    source.start();
    play.textContent = "■ Stop";
  } catch {
    if (request === run) {
      stop();
      byId("failure").textContent = "Preview unavailable. Save this preset to use it in Oxitone.";
    }
  } finally {
    if (request === run) play.dataset.loading = "false";
  }
});

function draw(sound) {
  stop();
  current = sound;
  play.dataset.loading = "false";
  const section = document.querySelector("section");
  section.hidden = !sound;
  if (!sound) return;
  for (const row of byId("results").children) row.setAttribute("aria-pressed", String(row.value === sound.id));
  byId("edition").textContent = capitalize(sound.role) + "   /   " + sound.bpm + " BPM";
  byId("name").textContent = sound.name;
  byId("description").textContent = sound.description;
  byId("meter").textContent =
    sound.integratedLufs.toFixed(1) + " LUFS   ·   " + sound.truePeakDbfs.toFixed(1) + " dBTP";
  byId("wave").replaceChildren(
    ...sound.waveform.map((h) => {
      const bar = document.createElement("i");
      bar.style.height = Math.max(2, h) + "%";
      return bar;
    }),
  );
  if (!fallback.hidden) fallback.src = sound.audio;
  byId("macros").replaceChildren(
    ...(sound.macroNames ?? []).map((label, i) => {
      const knob = document.createElement("span");
      knob.textContent = "M" + (i + 1) + "  " + label;
      return knob;
    }),
  );
  byId("snippet").textContent =
    'selectWavetablePresetPackage("' + sound.packageId + '")\n  .channel("' + sound.id + '")';
  byId("save").href = sound.patch;
  byId("save").download = sound.file;
}

function list() {
  const p = packs[pack.selectedIndex];
  document.documentElement.style.setProperty("--accent", accents[pack.selectedIndex]);
  const text = query.value.trim().toLowerCase();
  const sounds = p.sounds.filter(
    (s) =>
      (!role.value || s.role === role.value) &&
      [s.id, s.name, s.description, s.category, s.role, ...(s.macroNames ?? [])].join(" ").toLowerCase().includes(text),
  );
  sounds.sort((a, b) => roles.indexOf(a.role) - roles.indexOf(b.role));
  byId("download").download = p.id + ".zip";
  byId("download").href = p.zip;
  byId("count").textContent = sounds.length + " of " + p.count + " sounds";
  byId("reset").hidden = sounds.length > 0;
  byId("results").replaceChildren(
    ...sounds.map((s) => {
      const row = document.createElement("button");
      row.type = "button";
      row.value = s.id;
      const tag = document.createElement("span");
      tag.textContent = capitalize(s.role);
      row.append(s.name, tag);
      row.addEventListener("click", () => draw(s));
      return row;
    }),
  );
  draw(sounds.find((s) => s.id === current?.id) ?? sounds[0]);
}

pack.addEventListener("change", () => {
  query.value = "";
  list();
});
role.addEventListener("change", list);
query.addEventListener("input", list);
byId("reset").addEventListener("click", () => {
  role.value = "";
  query.value = "";
  list();
  query.focus();
});
window.addEventListener("pagehide", stop);
list();
