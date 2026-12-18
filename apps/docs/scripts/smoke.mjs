import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { chromium } from 'playwright';

const base = process.env.DOCS_TEST_URL ?? 'http://127.0.0.1:4174';
const out = new URL('../.generated/qa/', import.meta.url);
await mkdir(out, { recursive: true });
const chrome = process.env.CHROME_PATH ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const browser = await chromium.launch({ ...(existsSync(chrome) ? { executablePath: chrome } : {}), headless: true });
const context = await browser.newContext({
  viewport: { width: 1440, height: 1050 },
  colorScheme: 'light',
  reducedMotion: 'reduce',
  permissions: ['clipboard-read', 'clipboard-write']
});
const page = await context.newPage();
page.setDefaultTimeout(15000);
const errors = [];
page.on('pageerror', (error) => errors.push(error.message));
const checks = [];
const check = (name) => {
  checks.push(name);
  console.log(`PASS ${name}`);
};
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function open(route) {
  const response = await page.goto(new URL(route, base).href, { waitUntil: 'networkidle' });
  assert.equal(response.status(), 200, `HTTP status for ${route}`);
  await page.waitForFunction(() => !!document.documentElement.dataset.svedocsRoute);
  assert.equal(await page.locator('main').count(), 1, `One main landmark on ${route}`);
  assert.equal(await page.locator('h1').count(), 1, `One h1 heading on ${route}`);
}

async function noOverflow() {
  assert.ok(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1),
    `Horizontal overflow at ${page.url()}`
  );
}

async function shellExamples(expected) {
  const commands = await page.locator('main [data-language="sh"][data-copy]').evaluateAll((blocks) =>
    blocks.map((block) => ({
      copy: block.dataset.copy,
      lines: Array.from(block.querySelectorAll('.line'), (line) => line.textContent)
    }))
  );
  for (const command of expected) {
    assert.ok(
      commands.some(({ copy, lines }) => copy.includes(command) && lines.includes(command)),
      `Missing displayed or copyable command on ${page.url()}: ${command}`
    );
  }
}

try {
  let ready = false;
  for (let attempt = 0; attempt < 120; attempt++) {
    try {
      if ((await fetch(base)).ok) {
        ready = true;
        break;
      }
    } catch {
      // Wait for preview server
    }
    await pause(250);
  }
  assert.ok(ready, 'Preview server is available');

  await open('/');
  assert.match(await page.title(), /Oxitone/);
  await noOverflow();
  await page.getByRole('button', { name: '复制克隆命令', exact: true }).click();
  await page.getByRole('button', { name: '已复制克隆命令', exact: true }).waitFor();
  assert.match(await page.evaluate(() => navigator.clipboard.readText()), /backrunner\/oxitone/);
  await page.getByRole('button', { name: 'OXP 插件', exact: true }).click();
  assert.match(await page.locator('.example-code').innerText(), /oxitone\.json/);
  await page.getByRole('button', { name: '混音自动化', exact: true }).click();
  assert.match(await page.locator('.example-code').innerText(), /nonlinearFilter/);
  await page.screenshot({ path: new URL('home-desktop.png', out).pathname, fullPage: true });
  check('Landing page, live workbench tabs, and clipboard copy');

  await page.getByRole('button', { name: '切换为深色主题' }).click();
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark');
  await page.screenshot({ path: new URL('home-dark.png', out).pathname, fullPage: true });
  await page.reload({ waitUntil: 'networkidle' });
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark');
  await page.getByRole('button', { name: '切换为浅色主题' }).click();
  check('Dark mode toggle and persistence');

  await page.keyboard.press('Control+k');
  const dialog = page.getByRole('dialog', { name: '搜索文档' });
  await dialog.waitFor();
  await dialog.locator('input').fill('OXP');
  await dialog.locator('a[href^="/docs"]').first().waitFor();
  await dialog.locator('input').fill('zxq92741qqqqzzz');
  await dialog.getByText('没有找到相关内容，试试其他关键词。').waitFor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
  check('Keyboard search dialog and empty results');

  await open('/docs/plugins/oxp/');
  assert.equal(await page.locator('.sd-table-scroll .oxi-table-scroll, .oxi-table-scroll .sd-table-scroll').count(), 0);
  await noOverflow();
  await open('/docs/reference/effects/');
  await noOverflow();
  check('Chinese OXP and effects docs layout and single-wrapper tables');

  await open('/brand/');
  for (const anchor of await page.locator('main a[href^="/brand/"]').all()) {
    const href = await anchor.getAttribute('href');
    assert.equal((await fetch(new URL(href, base))).status, 200, href);
  }
  check('Brand asset downloads return HTTP 200');

  const missing = await page.goto(new URL('/not-a-real-oxitone-page/', base).href, { waitUntil: 'networkidle' });
  assert.equal(missing.status(), 404);
  assert.match(await page.locator('h1').innerText(), /找不到这个页面/);
  await noOverflow();
  check('404 recovery page renders cleanly');

  await open('/en/');
  assert.equal(await page.locator('html').getAttribute('lang'), 'en');
  assert.doesNotMatch(await page.locator('body').innerText(), /[\u4e00-\u9fff]/);
  await page.getByRole('button', { name: 'OXP Plugins', exact: true }).click();
  assert.match(await page.locator('.example-code').innerText(), /oxitone\.json/);
  await noOverflow();

  for (const enRoute of [
    '/en/brand/',
    '/docs/en/',
    '/docs/en/getting-started/',
    '/docs/en/plugins/oxp/',
    '/docs/en/studio/preview/',
    '/docs/en/reference/api/',
    '/docs/en/reference/effects/',
    '/docs/en/project/ci/'
  ]) {
    await open(enRoute);
    assert.equal(await page.locator('html').getAttribute('lang'), 'en');
    assert.doesNotMatch(await page.locator('body').innerText(), /[\u4e00-\u9fff]/, `Pure English route: ${enRoute}`);
    await noOverflow();
  }
  check('Pure English routes and landing workbench');

  await open('/docs/plugins/oxp/');
  await page.getByRole('button', { name: '语言', exact: true }).click();
  await page.getByRole('menuitemradio', { name: 'English', exact: true }).click();
  await page.waitForURL((url) => url.pathname.replace(/\/$/, '') === '/docs/en/plugins/oxp');
  await page.getByRole('button', { name: 'Locale', exact: true }).click();
  await page.getByRole('menuitemradio', { name: '简体中文', exact: true }).click();
  await page.waitForURL((url) => url.pathname.replace(/\/$/, '') === '/docs/plugins/oxp');
  check('Bilingual locale switcher round-trip');

  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
    await open('/');
    await noOverflow();
    if (width === 390) {
      await page.screenshot({ path: new URL('home-mobile.png', out).pathname, fullPage: true });
    }
    await open('/docs/plugins/oxp/');
    await noOverflow();
  }
  await page.getByRole('button', { name: '打开导航' }).click();
  await page.locator('.oxi-mobile-menu').waitFor();
  await page.keyboard.press('Escape');
  await page.locator('.oxi-mobile-menu').waitFor({ state: 'hidden' });
  check('Mobile 390px/320px responsive layout and navigation drawer');

  const archiveCommands = [
    'oxitone init draft.oxi',
    'oxitone unpack draft.oxi -o ./song',
    'oxitone pack ./song -o version-two.oxi',
    'pnpm build:daw'
  ];
  for (const prefix of ['/docs/', '/docs/en/']) {
    for (const route of ['', 'getting-started/', 'getting-started/examples/']) {
      await open(prefix + route);
      assert.match(await page.locator('main').innerText(), /Glass Harbor/);
      const guide = await page.locator(`main a[href^="${prefix}studio/preview"]`).first().getAttribute('href');
      assert.equal(guide.replace(/\/$/, ''), prefix + 'studio/preview');
      if (route === 'getting-started/') await shellExamples([...archiveCommands, 'open target/release/Oxitone.app']);
      await noOverflow();
    }
  }
  check('Bilingual start pages link to Glass Harbor and show copyable .oxi commands');

  for (const locale of ['', 'en/']) {
    const prefix = '/docs/' + locale;
    for (const [route, image] of [
      ['studio/preview/', locale ? 'preview-dark.png' : 'preview-light.png'],
      ['plugins/plugin-ui/', 'wavetable.png']
    ]) {
      await open(prefix + route);
      // Svedocs generates hashed WebP previews. The linked PNG must keep the native resolution.
      const basename = image.slice(0, -4);
      const screenshot = page.locator(
        `main img[src="/screenshots/${image}"], main img[src^="/_svedocs/images/${basename}-"]`
      ).first();
      await screenshot.scrollIntoViewIfNeeded();
      await screenshot.evaluate((image) => image.decode());
      assert.ok(await screenshot.evaluate((image) => image.naturalWidth >= 800 && !!image.alt));
      const originals = route === 'studio/preview/' ? ['preview-light.png', 'preview-dark.png'] : [image];
      for (const name of originals) {
        const link = page.locator(`main a[href="/screenshots/${name}"]`).first();
        await link.waitFor({ state: 'visible' });
        const width = await link.evaluate(async (link) => {
          const full = new Image();
          full.src = link.href;
          await full.decode();
          return full.naturalWidth;
        });
        assert.ok(width >= 1440, `${name} should link to a full-size screenshot`);
      }
      await page.screenshot({ path: new URL(`${locale ? 'en' : 'zh'}-${basename}-320.png`, out).pathname });
      if (route === 'studio/preview/') {
        await shellExamples(archiveCommands);
        if (locale) assert.equal(await page.locator('#single-file-projects').count(), 1);
      }
      await noOverflow();
    }
  }
  check('Bilingual DAW commands, single-file link and native screenshots at 320px');

  const sources = JSON.parse(await readFile(new URL('../.generated/sources.json', import.meta.url), 'utf8'));
  for (let i = 0; i < sources.length; i += 8) {
    await Promise.all(
      sources.slice(i, i + 8).map(async ({ route }) => {
        const response = await fetch(new URL(route, base));
        assert.equal(response.status, 200, route);
        const html = await response.text();
        assert.ok(html.includes('<h1'), `Prerendered content: ${route}`);
      })
    );
  }

  for (const [route, needle] of [
    ['/llms.txt', 'Oxitone'],
    ['/llms-full.txt', 'oxitone_plugin_entry_v1'],
    ['/docs/plugins/oxp/index.md', 'OXP'],
    ['/docs/en/plugins/oxp/index.md', 'oxitone oxp pack'],
    ['/sitemap.xml', 'oxitone.alkinum.com'],
    ['/robots.txt', 'Sitemap']
  ]) {
    const response = await fetch(new URL(route, base));
    assert.equal(response.status, 200, route);
    assert.ok((await response.text()).includes(needle), route);
  }
  check(`All ${sources.length} prerendered routes, markdown twins, llms.txt, and SEO endpoints`);

  assert.deepEqual(errors, [], 'No browser runtime errors');
  await writeFile(new URL('summary.json', out), JSON.stringify({ base, pages: sources.length, checks, errors }, null, 2) + '\n');
  console.log(`Completed ${checks.length} browser checks across ${sources.length} pages.`);
} finally {
  await browser.close();
}
