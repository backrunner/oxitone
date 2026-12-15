/** Exercise the exported, file-based browser without a system audio device. */
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { launchSilentBrowser, silentPage } from "../silent-browser.mjs";

const output = resolve(import.meta.dirname, "../../../../target/examples");
const browser = await launchSilentBrowser();
try {
  for (const [width, colorScheme] of [
    [1120, "dark"],
    [375, "light"],
  ]) {
    const page = await silentPage(browser, { viewport: { width, height: 850 }, colorScheme });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => {
      HTMLMediaElement.prototype.play = () => {
        throw new Error("Hardware playback is disabled");
      };
    });
    await page.goto(pathToFileURL(resolve(output, "Oxitone.html")).href);
    const counts = {
      paperRoom: 18,
      tidalGrid: 24,
      criticalMass: 18,
      ironArc: 18,
      highline: 18,
      chromeBounce: 18,
      openSky: 22,
      essentials: 16,
      nightBus: 18,
    };
    assert.equal(await page.locator("#pack option").count(), Object.keys(counts).length);
    let total = 0;
    for (const [id, size] of Object.entries(counts)) {
      await page.selectOption("#pack", id);
      const count = await page.locator("#results button").count();
      total += count;
      assert.equal(count, size);
      assert.equal(await page.locator("#download").getAttribute("download"), id + ".zip");
    }
    assert.equal(total, 170);
    await page.selectOption("#role", "sub");
    assert.equal(await page.locator("#results button").count(), 2);
    await page.locator("#query").fill("missing sound");
    assert.equal(await page.locator("section").isVisible(), false);
    await page.locator("#reset").click();
    await page.locator("#query").fill("chord");
    await page.locator("#query").fill("amber");
    assert.equal(await page.locator("#results button").count(), 1);
    assert.equal(await page.locator("h1").textContent(), "Amber Stab");
    await page.locator("#query").clear();
    await page.locator("button[value='clubWeight']").click();
    assert.equal(await page.locator("h1").textContent(), "Club Weight");
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await page.evaluate(() => scrollTo(0, 0));
    await page.screenshot({ path: resolve(output, "library-" + colorScheme + ".png") });
    assert.deepEqual(await page.evaluate(() => globalThis.oxitoneTestAudioSinks), []);
    await page.locator("#play").click();
    await page.waitForFunction(() => document.querySelector("#play").textContent.includes("Stop"), undefined, {
      timeout: 3000,
    });
    assert.deepEqual(await page.evaluate(() => globalThis.oxitoneTestAudioSinks), [
      { sink: { type: "none" }, state: "running" },
    ]);
    await page.locator("#play").click();
    await page.locator("#play").click();
    await page.selectOption("#pack", "paperRoom");
    assert.equal(await page.locator("#play").textContent(), "▶ Play");
    for (const [button, name, path] of [
      ["#download", "paperRoom.zip", "paperRoom.zip"],
      ["#save", "porcelainTines.oxitonepreset.json", "genre-bank/lofi/porcelainTines.oxitonepreset.json"],
    ]) {
      const [download] = await Promise.all([page.waitForEvent("download"), page.locator(button).click()]);
      assert.equal(download.suggestedFilename(), name);
      assert.deepEqual(await readFile(await download.path()), await readFile(resolve(output, path)));
    }
    assert.deepEqual(errors, []);
    console.log(width, colorScheme, total, "presets, silent sink and both downloads OK");
    await page.close();
  }
} finally {
  await browser.close();
}
