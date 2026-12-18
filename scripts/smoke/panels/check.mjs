/* global document, innerWidth */
/** Exercise the exact gallery we distribute. No server or audio device is needed. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { launchSilentBrowser, silentPage } from "../../../examples/web/scripts/silent-browser.mjs";
import { effects, instruments, visualizers } from "./catalog.mjs";

const report = fileURLToPath(new URL("../../../target/daw-review/release", import.meta.url));
const name = "Oxitone Panels";
const stage = mkdtempSync(join(tmpdir(), "oxitone-gallery-"));
const gallery = join(stage, name);
const devices = [...instruments, ...effects, ...visualizers];
const base = pathToFileURL(join(gallery, "index.html")).href;

async function downloadProject(page, id) {
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#example").click()]);
  assert.equal(await file.failure(), null);
  assert.equal(file.suggestedFilename(), id + ".oxi");
  assert(readFileSync(await file.path()).equals(readFileSync(join(gallery, "examples", id + ".oxi"))), id);
  await file.delete();
  assert.equal(page.url(), base + "#" + id);
}

function unpack() {
  execFileSync("/usr/bin/ditto", ["-x", "-k", join(report, name + ".zip"), stage]);
  const names = readdirSync(gallery, { recursive: true, withFileTypes: true }).filter((entry) => !entry.isDirectory());
  assert.equal(names.length, 4 + devices.length * 3, "Unexpected files in gallery");
  for (const theme of ["dark", "light-narrow"]) {
    for (const device of devices) {
      const source = (visualizers.includes(device) ? "live-" : "release-") + theme;
      const path = join(report, "../../builtin-panels", source, device + ".png");
      const file = readFileSync(join(gallery, "examples", device + ".oxi"));
      assert.equal(file.subarray(0, 4).toString("ascii"), "OXI1");
      assert(
        file.equals(readFileSync(join(report, "../../builtin-panels", source, device + ".oxi"))),
        "Changed project: " + device,
      );
      assert(
        readFileSync(join(gallery, theme, device + ".png")).equals(readFileSync(path)),
        "Changed capture: " + device,
      );
    }
  }
}

async function browse(browser) {
  const failures = [];
  const page = await silentPage(browser, { viewport: { width: 1440, height: 920 }, offline: true });
  page.setDefaultTimeout(10000);
  page.on("pageerror", (e) => failures.push(e.message));
  page.on("request", (r) => {
    if (!r.url().startsWith("file:")) failures.push("external " + r.url());
  });
  const grab = async (name) => page.screenshot({ path: join(report, "gallery-" + name + ".png") });
  const active = () => page.locator("nav button[aria-current]").getAttribute("data-id");
  const check = async () => {
    const id = await active();
    assert.equal(await page.locator("#example").getAttribute("download"), id + ".oxi");
    assert((await page.locator("#example").innerText()).includes(await page.locator("h1").innerText()));
    assert((await page.locator("#open").innerText()).includes(instruments.includes(id) ? "乐器" : "Keys"));
    const result = await page.evaluate(async () => {
      const images = [...document.querySelectorAll("figure img")];
      await Promise.all(images.map((im) => im.decode()));
      return {
        ok: images.every(
          (im) =>
            im.complete &&
            im.naturalWidth >= 1440 &&
            im.hasAttribute("width") &&
            im.hasAttribute("height") &&
            im.src === im.closest("a").href &&
            im.alt.length > 2,
        ),
        warning: !document.querySelector("#error").hidden,
        overflow: document.documentElement.scrollWidth - innerWidth,
      };
    });
    assert(result.ok && !result.warning && result.overflow <= 1, JSON.stringify(result));
  };
  await page.goto(base);
  assert.equal(await page.getByRole("img", { name: "Oxitone", exact: true }).count(), 1);
  assert.deepEqual(await page.evaluate(() => globalThis.oxitoneTestAudioSinks), []);
  assert.equal(await page.locator("nav button").count(), 52);
  assert.equal(await active(), "wavetable");
  await check();
  await grab("wide");
  for (let i = 0; i < 52; i++) {
    const button = page.locator("nav button").nth(i);
    await button.click({ timeout: 8000 });
    assert.equal(await active(), await button.getAttribute("data-id"));
    await check();
    await downloadProject(page, await active());
  }
  await page.locator("#next").click();
  assert.equal(await active(), "wavetable");
  await page.keyboard.press("ArrowLeft");
  assert.equal(await active(), "loudness");
  await page.keyboard.press("/");
  assert(await page.locator("#search").evaluate((el) => document.activeElement === el));
  await page.keyboard.type("TAPE");
  assert.equal(await page.locator("nav button:visible").count(), 1);
  assert.equal(await active(), "tape");
  assert.equal(await page.locator("nav section:visible h2 span").textContent(), "1");
  await check();
  await grab("search");
  await page.locator("#search").fill("empty-source");
  assert(await page.locator("#empty").isVisible());
  assert(await page.locator("#next").isDisabled());
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("nav button:visible").count(), 52);
  await page.locator("[data-mode=compact]:is(button)").click();
  assert(!(await page.locator(".wide").isVisible()));
  await check();
  await grab("compact");
  await page.locator("[data-mode=wide]:is(button)").click();
  assert(!(await page.locator(".compact").isVisible()));
  await check();
  await page.locator("[data-mode=both]:is(button)").click();
  await page.setViewportSize({ width: 1060, height: 720 });
  await check();
  await grab("medium");
  for (const width of [760, 390, 320]) {
    await page.setViewportSize({ width, height: 820 });
    assert(await page.locator("#device").isVisible());
    await page.locator("#device").selectOption("multiband-transient");
    await check();
    await page.locator("#device").selectOption("spectrum");
    await check();
    assert.equal(await active(), "spectrum");
    await page.locator("button[data-mode=compact]").click();
    await check();
    await page.locator("button[data-mode=both]").click();
    await check();
    if (width === 390) await grab("mobile");
  }
  await page.goto(base + "#reverb");
  await page.waitForFunction(() => document.querySelector("h1").textContent === "Reverb");
  await check();
  assert.deepEqual(failures, []);
  assert.deepEqual(await page.evaluate(() => globalThis.oxitoneTestAudioSinks), []);
  console.log(
    "Verified offline ZIP on 52 downloads × 2 originals, search, keys, modes, deep links, 1440/1060/760/390/320px",
  );
}
try {
  unpack();
  const browser = await launchSilentBrowser();
  try {
    await browse(browser);
  } finally {
    await browser.close();
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}
