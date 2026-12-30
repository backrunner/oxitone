import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { measurePrecision } from "./measure-precision.mjs";
import { checkExport } from "./check-export.mjs";
import { measureLoop } from "./measure-loop.mjs";
import { launchSilentBrowser, silentPage } from "./silent-browser.mjs";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const output = new URL("../../../target/examples/wasm/", import.meta.url);
await mkdir(output, { recursive: true });
let server;
async function resolveTargetUrl() {
  if (process.env.OXITONE_WEB_URL) return process.env.OXITONE_WEB_URL;
  if (process.env.OXITONE_WEB_PORT) return `http://127.0.0.1:${process.env.OXITONE_WEB_PORT}`;
  server = spawn(process.execPath, [fileURLToPath(new URL("./dev.mjs", import.meta.url))], {
    cwd: root,
    env: { ...process.env, OXITONE_WEB_PORT: "0" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  return new Promise((resolve, reject) => {
    let log = "";
    const timeout = setTimeout(() => reject(new Error("web server timed out: " + log)), 30000);
    server.stdout.on("data", (chunk) => {
      log += chunk;
      const match = log.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timeout);
        resolve(match[0]);
      }
    });
    server.stderr.on("data", (chunk) => {
      log += chunk;
    });
    server.on("exit", (code) => {
      clearTimeout(timeout);
      reject(new Error("web server exited " + code + ": " + log));
    });
  });
}
const browser = await launchSilentBrowser();
const page = await silentPage(browser, { viewport: { width: 1280, height: 900 }, colorScheme: "dark" });
const errors = [];
page.on("pageerror", (error) => errors.push(error.message));
const report = { browser: browser.version(), songs: [] };
async function measure() {
  return page.evaluate(async () => {
    let peak = 0,
      square = 0,
      samples = 0;
    for (let i = 0; i < 40; i++) {
      const data = new Float32Array(1024);
      window.oxitone.analyser.getFloatTimeDomainData(data);
      for (const v of data) {
        peak = Math.max(peak, Math.abs(v));
        square += v * v;
        samples++;
      }
      await new Promise((resolve) => setTimeout(resolve, 25));
    }
    return {
      peak,
      rms: Math.sqrt(square / samples),
      diagnostics: window.oxitone.session.diagnostics(),
      state: await window.oxitone.session.state(),
    };
  });
}
try {
  assert.equal(page.url(), "about:blank");
  assert.deepEqual(await page.evaluate(() => window.oxitoneTestAudioSinks), []);
  await assert.rejects(
    page.evaluate(() => new AudioContext({ sinkId: { type: "none" } })),
    /No safe audio sink in this document/,
  );
  const url = await resolveTargetUrl();
  console.log("[smoke] Web Audio at", url, "· no-device sink required; invalid-update rejection is intentional.");
  await page.goto(url);
  assert(await page.evaluate(() => crossOriginIsolated));
  report.offlineExport = await checkExport(page);
  await page.click("#play");
  await page.waitForFunction(() => window.oxitone && document.querySelector("#play").textContent === "Pause");
  await page.waitForTimeout(500);
  const initial = await measure();
  assert(initial.peak > 0.01);
  report.songs.push({ song: "glass", ...initial });
  const policyError = await page.evaluate(async () => {
    const { session, project } = window.oxitone;
    try {
      await session.update(project, { buffering: "unsupported" });
      return null;
    } catch (error) {
      return { code: error.code, message: error.message };
    }
  });
  assert.equal(policyError?.code, "InvalidProject");
  assert.match(policyError.message, /buffering/);
  await page.click("#invalid");
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("rejected"));
  assert((await measure()).peak > 0.01);
  await page.click("#update");
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("softer"));
  assert((await measure()).peak > 0.01);
  await page.click("#play");
  await page.waitForTimeout(250);
  const paused = await measure();
  assert.equal(paused.peak, 0);
  assert.equal(paused.state.state, "paused");
  const tenSeconds = initial.diagnostics.sampleRate * 10;
  await page.evaluate((frame) => window.oxitone.session.seek(frame), tenSeconds);
  const seek = await page.evaluate(() => window.oxitone.session.state());
  assert.equal(seek.cursor, String(tenSeconds));
  await page.click("#play");
  const resumed = await measure();
  assert(resumed.peak > 0.01);
  assert.equal(resumed.diagnostics.sampleRate, initial.diagnostics.sampleRate);
  report.afterUpdatesAndSeek = resumed.diagnostics;
  await page.screenshot({ path: new URL("web-audio-dark.png", output).pathname });
  await page.emulateMedia({ colorScheme: "light" });
  await page.screenshot({ path: new URL("web-audio-light.png", output).pathname });
  if (initial.diagnostics.sampleRate === 48000) {
    // Exercise a block as large as the normal render horizon. The next
    // block must be queued while part of the previous block remains.
    await page.evaluate(async () => {
      const { project, session } = window.oxitone;
      const snapshot = "snapshot" in project ? project.snapshot() : project;
      await session.update({ ...snapshot, blockSize: 2048 });
    });
    await page.waitForFunction(() => window.oxitone.session.diagnostics().running);
    const large = await measure();
    assert.equal(large.state.blockSize, 2048);
    assert(large.peak > 0.01);
    assert(BigInt(large.state.cursor) > BigInt(resumed.state.cursor) + 2048n);
    report.largeBlock = {
      ...large.diagnostics,
      newUnderruns: large.diagnostics.underruns - resumed.diagnostics.underruns,
    };
  }
  const songUrl = "**/songs/after-the-horizon.snapshot.json";
  let exportBlocked;
  await page.route(songUrl, async (route) => {
    exportBlocked = await page.isDisabled("#export");
    await route.fulfill({ status: 404 });
  });
  await page.selectOption("#song", { value: "after-the-horizon" });
  await page.waitForFunction(() => document.querySelector("#status").textContent.includes("example:horizon"));
  await page.unroute(songUrl);
  assert.equal(exportBlocked, true, "Do not export the previous song while switching");
  assert(await page.isEnabled("#export"));
  assert.equal(await page.inputValue("#song"), "glass");
  await page.click("#play");
  await page.waitForFunction(() => window.oxitone.session.diagnostics().running);
  assert((await measure()).peak > 0.01);
  const fullSong = process.env.OXITONE_WEB_FULL_SONGS;
  if (fullSong === "1" || fullSong === "continuous") {
    for (const slug of ["after-the-horizon"]) {
      console.log(
        "Loading",
        slug,
        await page.locator("#song option").evaluateAll((options) => options.map((option) => option.value)),
      );
      await page.selectOption("#song", { value: slug });
      await page.waitForFunction(
        () =>
          window.oxitone?.project?.name?.startsWith("After the Horizon") &&
          document.querySelector("#status").textContent === "Ready · Rust engine",
        slug,
        { timeout: 120000 },
      );
      const baseline = await page.evaluate(() => window.oxitone.session.diagnostics().underruns);
      await page.click("#play");
      if (fullSong === "continuous") {
        await page.waitForFunction(() => window.oxitone.session.diagnostics().running);
        report.loop = await measureLoop(page, output, baseline);
        if (initial.diagnostics.sampleRate === 48000) assert(report.loop.maxBufferedFrames > 2048);
      } else {
        await page.evaluate(() => window.oxitone.session.seek(window.oxitone.session.context.sampleRate * 60));
      }
      await page.waitForTimeout(500);
      const result = await measure();
      assert(result.peak > 0.01);
      report.songs.push({ song: slug, ...result });
    }
  }
  report.precision = await measurePrecision(page, initial.diagnostics.sampleRate);
  report.errors = errors;
  assert.deepEqual(errors, []);
  report.audioSinks = await page.evaluate(() => window.oxitoneTestAudioSinks);
  assert(report.audioSinks.length > 0 && report.audioSinks.every((context) => context.sink.type === "none"));
  report.disposed = await page.evaluate(async () => {
    const s = window.oxitone.session;
    await s.dispose();
    await s.context.close();
    try {
      await s.state();
      return false;
    } catch {
      return s.context.state === "closed";
    }
  });
  assert(report.disposed);
  await writeFile(new URL("browser-report.json", output), JSON.stringify(report, null, 2) + "\n");
  console.log(JSON.stringify(report, null, 2));
  if (report.loop) assert.equal(report.loop.newUnderruns, 0, "full-song playback underruns");
} finally {
  await browser.close();
  server?.kill("SIGTERM");
}
