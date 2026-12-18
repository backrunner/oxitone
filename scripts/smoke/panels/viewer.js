/* global document, window, history, location */
// A plain script so the exported gallery also works directly from file://.
"use strict";

const select = (name) => document.querySelector(name);
const buttons = Array.from(document.querySelectorAll("nav button"));
const tabs = Array.from(document.querySelectorAll("[data-mode]:is(button)"));
const input = select("#search");
const picker = select("#device");
const compact = window.matchMedia("(max-width: 760px)");
const frames = select(".frames");
const projects = JSON.parse(select("#projects").textContent);
let active;
let mode = "both";

function label(button) {
  return button.lastChild.textContent;
}

function visibleDevices() {
  return buttons.filter((button) => !button.hidden);
}

function setMode(value) {
  mode = value;
  frames.dataset.mode = mode;
  for (const tab of tabs) tab.setAttribute("aria-pressed", String(tab.dataset.mode === mode));
}

function showFrame(selector, folder, button) {
  const link = select(selector + " a");
  const image = link.querySelector("img");
  const path = folder + "/" + button.dataset.id + ".png";
  image.alt = label(button) + (folder === "dark" ? " 深色工作区" : " 浅色窄窗");
  image.onerror = () => {
    select("#error").hidden = false;
  };
  image.src = path;
  link.href = path;
}

function updateCounter() {
  const shown = visibleDevices();
  const index = shown.indexOf(active);
  select("#counter").textContent = (index < 0 ? "–" : index + 1) + " / " + shown.length;
  for (const id of ["#back", "#next"]) select(id).disabled = shown.length < 2;
  select("#empty").hidden = shown.length !== 0;
}

function choose(button, scroll = true) {
  active?.removeAttribute("aria-current");
  active = button;
  active.setAttribute("aria-current", "true");
  if (scroll && !compact.matches) button.scrollIntoView({ block: "nearest" });
  select("#error").hidden = true;
  const id = button.dataset.id;
  select("h1").textContent = label(button);
  select("#source").textContent = button.dataset.live === "true" ? "模拟播放 · 实测信号" : "工程参数";
  const project = select("#example");
  project.download = id + ".oxi";
  project.href = "data:application/octet-stream;base64," + projects[id];
  project.textContent = "下载 " + label(button) + " 工程 (.oxi)";
  select("#open").textContent =
    button.dataset.instrument === "true"
      ? "打开后，点轨道左侧的乐器图标。"
      : "打开后，点混音台 Keys 下的第一个效果器。";
  picker.value = id;
  showFrame(".wide", "dark", button);
  showFrame(".compact", "light-narrow", button);
  document.title = label(button) + " · Oxitone";
  if (location.hash !== "#" + id) history.replaceState(null, "", "#" + id);
  updateCounter();
}

function step(by) {
  const devices = visibleDevices();
  if (!devices.length) return;
  choose(devices[(devices.indexOf(active) + by + devices.length) % devices.length]);
}

function filter() {
  const normalize = (s) => s.trim().toLowerCase().replace(/[\s-]/gu, "");
  const query = compact.matches ? "" : normalize(input.value);
  for (const button of buttons) {
    const haystack =
      label(button) + button.dataset.id + button.closest("section").querySelector("h2").firstChild.textContent;
    button.hidden = !normalize(haystack).includes(query);
  }
  for (const section of document.querySelectorAll("section")) {
    const count = section.querySelectorAll("button:not([hidden])").length;
    section.hidden = count === 0;
    section.querySelector("h2 span").textContent = count;
  }
  if (active.hidden && visibleDevices().length) choose(visibleDevices()[0]);
  else updateCounter();
}

for (const section of document.querySelectorAll("nav section")) {
  const group = document.createElement("optgroup");
  group.label = section.querySelector("h2").firstChild.textContent.trim();
  for (const button of section.querySelectorAll("button")) {
    const option = document.createElement("option");
    option.value = button.dataset.id;
    option.textContent = label(button);
    group.append(option);
    button.addEventListener("click", () => choose(button, false));
  }
  picker.append(group);
}

const findDevice = (id) => buttons.find((b) => b.dataset.id === id) ?? buttons[0];
picker.addEventListener("change", () => choose(findDevice(picker.value)));
tabs.forEach((tab) => tab.addEventListener("click", () => setMode(tab.dataset.mode)));
input.addEventListener("input", filter);
compact.addEventListener("change", filter);
select("#back").addEventListener("click", () => step(-1));
select("#next").addEventListener("click", () => step(1));
window.addEventListener("keydown", (event) => {
  if (event.metaKey || event.ctrlKey || event.altKey || event.target === picker) return;
  if (event.target === input) {
    if (event.key === "Escape") {
      input.value = "";
      filter();
      input.blur();
    }
    return;
  }
  if (event.key === "ArrowLeft") step(-1);
  else if (event.key === "ArrowRight") step(1);
  else if (event.key === "/" && !compact.matches) {
    event.preventDefault();
    input.focus();
  }
});
window.addEventListener("hashchange", () => {
  input.value = "";
  filter();
  choose(findDevice(location.hash.slice(1)));
});

setMode(mode);
choose(findDevice(location.hash.slice(1)));
