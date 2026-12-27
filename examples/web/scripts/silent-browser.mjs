import { chromium } from "playwright";

/** Test audio never opens an output device. Muting is an additional safeguard. */
export function launchSilentBrowser() {
  return chromium.launch({
    headless: true,
    ...(process.env.OXITONE_CHROME_PATH ? { executablePath: process.env.OXITONE_CHROME_PATH } : {}),
    args: ["--autoplay-policy=no-user-gesture-required", "--mute-audio"],
  });
}

export async function silentPage(browser, options = {}) {
  const requested = process.env.OXITONE_WEB_TEST_SAMPLE_RATE;
  const rate = requested === undefined ? 0 : Number(requested);
  if (requested !== undefined && ![44100, 48000, 88200, 96000, 176400, 192000].includes(rate)) {
    throw new RangeError("Invalid test sample rate");
  }
  const page = await browser.newPage(options);
  await page.addInitScript((rate) => {
    const NativeContext = globalThis.AudioContext;
    const contexts = [];
    globalThis.AudioContext = class SilentAudioContext extends NativeContext {
      constructor(options = {}) {
        super({ ...options, ...(rate ? { sampleRate: rate } : {}), sinkId: { type: "none" } });
        if (this.sinkId?.type !== "none" || (rate && this.sampleRate !== rate)) {
          void this.close();
          throw new Error("Tests require AudioContext sinkId:{type:'none'}; system output is forbidden");
        }
        contexts.push(this);
      }
      setSinkId(sink) {
        if (sink?.type !== "none") return Promise.reject(new Error("Tests cannot select a system audio output"));
        return super.setSinkId({ type: "none" });
      }
    };
    Object.defineProperty(globalThis, "oxitoneTestAudioSinks", {
      get: () =>
        contexts.map((context) => ({ sink: { type: context.sinkId?.type ?? context.sinkId }, state: context.state })),
    });
  }, rate);
  return page;
}
