import { cp, mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import matter from 'gray-matter';

const docsDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = path.resolve(docsDir, '../..');
const outputDir = path.join(docsDir, '.generated/content');
const githubBlob = 'https://github.com/backrunner/oxitone/blob/main/';

const sources = [];

const isEnglishDestination = (dest) => dest.startsWith('docs/en/') || dest.startsWith('pages/en/');

async function listFiles(dir) {
  const entries = await readdir(dir, { withFileTypes: true });
  const nested = await Promise.all(
    entries.map((entry) => (entry.isDirectory() ? listFiles(path.join(dir, entry.name)) : [path.join(dir, entry.name)]))
  );
  return nested.flat();
}

function add(source, destination, title, description, options = {}) {
  const { order } = options;
  sources.push({
    source,
    destination,
    title,
    description,
    ...(order === undefined ? {} : { order })
  });
}

// Sync canonical English repository documentation directly into /docs/en/*
// so the docs site never drifts from the repository source of truth.
const syncedEnglishDocs = [
  ['docs/oxp.md', 'docs/en/plugins/oxp.md', 'OXP & Plugin ABI', 'Standalone single-plugin packaging (OXP1 solid & directory bundle), cross-arch targets, oxitone.json resolution, and Plugin ABI SDKs.', 2],
  ['docs/plugin-ui.md', 'docs/en/plugins/plugin-ui.md', 'Instrument & Effect Windows', 'Native GPUI instrument/effect panels, interactive parameter graphs, declarative ui/panel.json manifests, and VST3 state capture.', 3],
  ['docs/preview.md', 'docs/en/studio/preview.md', 'Native Preview & GPUI DAW', 'Build Oxitone.app, share editable .oxi projects, use CLI preview and work with VS Code.', 2],
  ['docs/web.md', 'docs/en/studio/web.md', 'Wasm & Web Audio', 'Import-free Rust WebAssembly engine (oxitone.wasm & oxitone-lite.wasm), WasmEngine, and SharedArrayBuffer AudioWorklet playback.', 3],
  ['docs/api.md', 'docs/en/reference/api.md', 'Authoring & Native API Guide', 'TypeScript authoring classes, instruments, samples, mixer, automation, persistence, pure-Rust host crate, and native addon facade.', 2],
  ['docs/effects.md', 'docs/en/reference/effects.md', '40 Built-in Electronic Effects', 'Complete catalog of Oxitone stereo effects, parameters, crossover guidance, sidechain routing, and mix/bypass automation.', 3],
  ['docs/migrations.md', 'docs/en/reference/migrations.md', 'Compatibility & Migration Notes', 'Wire version contracts, Plugin ABI & OXP transition guide, and behavioral changes across pre-1.0 development.', 4],
  ['docs/ci.md', 'docs/en/project/ci.md', 'Testing, Benchmarks & macOS CI', 'Apple Silicon & Intel CI verification, Node/Bun/Deno runtime parity checks, silent audio sinks, and Criterion DSP benchmarks.', 2]
];

for (const [source, dest, title, description, order] of syncedEnglishDocs) {
  add(source, dest, title, description, { order });
}

// Include all curated authored pages and docs from apps/docs/content/.
for (const file of (await listFiles(path.join(docsDir, 'content'))).sort()) {
  if (!file.endsWith('.md')) continue;
  add(path.relative(repoRoot, file), path.relative(path.join(docsDir, 'content'), file));
}

const routeFromDest = (destination) =>
  '/' +
  destination
    .replace(/\.md$/, '')
    .replace(/\/index$/, '')
    .replace(/^pages\/?/, '')
    .replace(/\/$/, '');

const zhRoutes = new Map();
const enRoutes = new Map();
for (const entry of sources) {
  const route = routeFromDest(entry.destination) || '/';
  const map = isEnglishDestination(entry.destination) ? enRoutes : zhRoutes;
  map.set(entry.source, route);
}

// Keep the DAW screenshots local on both the site and the repository guides.
const screenshotAssets = ['preview-light.png', 'preview-dark.png', 'wavetable.png'];
for (const name of screenshotAssets) {
  enRoutes.set('assets/screenshots/' + name, '/screenshots/' + name);
  zhRoutes.set('assets/screenshots/' + name, '/screenshots/' + name);
}

// Allow repo-relative docs/*.md links inside synced English docs to resolve to site routes.
for (const [source, dest] of syncedEnglishDocs) {
  enRoutes.set(source, routeFromDest(dest));
  zhRoutes.set(source, routeFromDest(dest.replace(/^docs\/en\//, 'docs/')));
}

function rewriteLinks(content, source, locale) {
  const primary = locale === 'en' ? enRoutes : zhRoutes;
  const fallback = locale === 'en' ? zhRoutes : enRoutes;
  // Preserve fenced code blocks byte-for-byte.
  return content
    .split(/(```[\s\S]*?```|~~~[\s\S]*?~~~)/g)
    .map((part, index) => {
      if (index % 2) return part;
      return part.replace(/(!?\[[^\]\n]*\]\()([^\s)]+)([^)]*\))/g, (all, prefix, target, suffix) => {
        if (/^(?:[a-z]+:|\/|#)/i.test(target)) return all;
        const [pathname, hash] = target.split('#');
        const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(source), pathname));
        const mapped = primary.get(resolved) ?? fallback.get(resolved);
        const url = mapped ?? githubBlob + resolved;
        return prefix + url + (hash ? '#' + hash : '') + suffix;
      });
    })
    .join('');
}

await rm(outputDir, { recursive: true, force: true });

for (const entry of sources) {
  const english = isEnglishDestination(entry.destination);
  let body = await readFile(path.join(repoRoot, entry.source), 'utf8');
  if (entry.title) {
    body = body.replace(/^# [^\n]*\n/, '');
    body = `---\ntitle: ${JSON.stringify(entry.title)}\ndescription: ${JSON.stringify(entry.description)}\n${entry.order === undefined ? '' : `order: ${entry.order}\n`}source: ${entry.source}\n---\n\n${body}`;
  } else {
    body = body.replace(/^---\n/, `---\nsource: ${entry.source}\n`);
  }

  const { data } = matter(body);
  if (!data.image) {
    if (!data.title || !data.description) {
      throw new Error(`Missing title or description frontmatter in ${entry.source}`);
    }
    const imageAlt = `${data.title} · Oxitone ${english ? 'Docs' : '文档'}`;
    body = body.replace(
      /^---\n/,
      `---\nimage: /brand/overview.png\nimageWidth: 1440\nimageHeight: 1024\nimageType: image/png\nimageAlt: ${JSON.stringify(imageAlt)}\n`
    );
  }

  if (english) {
    const frontmatterEnd = body.indexOf('\n---\n', 4) + 5;
    body = `${body.slice(0, frontmatterEnd)}\n<div lang="en">\n\n${body.slice(frontmatterEnd)}\n</div>\n`;
  }

  body = rewriteLinks(body, entry.source, english ? 'en' : 'zh');

  const target = path.join(outputDir, entry.destination);
  await mkdir(path.dirname(target), { recursive: true });
  await writeFile(target, body);
}

const staticBrandDir = path.join(docsDir, 'static/brand');
const staticShotsDir = path.join(docsDir, 'static/screenshots');
await mkdir(staticBrandDir, { recursive: true });
await mkdir(staticShotsDir, { recursive: true });

const brandAssets = [
  'oxitone-app-icon.png',
  'oxitone-app-icon.svg',
  'oxitone-logo-dark.svg',
  'oxitone-logo-light.svg',
  'oxitone-logo-mono.svg',
  'oxitone-mark.svg',
  'overview.png',
  'overview.svg'
];
for (const name of brandAssets) {
  await cp(path.join(repoRoot, 'assets/brand', name), path.join(staticBrandDir, name));
}

for (const name of screenshotAssets) {
  await cp(path.join(repoRoot, 'assets/screenshots', name), path.join(staticShotsDir, name));
}

await writeFile(
  path.join(docsDir, '.generated/sources.json'),
  JSON.stringify(
    sources.map((item) => ({ ...item, route: routeFromDest(item.destination) || '/' })),
    null,
    2
  ) + '\n'
);

console.log(
  `Prepared ${sources.length} documentation pages, ${brandAssets.length} brand assets, and ${screenshotAssets.length} studio screenshots.`
);
