<script lang="ts">
  import { ArrowRight, ArrowUpRight, BookOpen, Braces, Check, Copy, GitBranch, Package, Sliders, Terminal } from '@lucide/svelte';
  import { resolveLocalizedHref } from 'svedocs/theme/headless';
  import type { SvedocsThemeContext } from 'svedocs/theme/types';
  import { getLandingCopy } from './landing-copy.ts';

  let { context }: { context: SvedocsThemeContext } = $props();
  let example = $state(0);
  let copied = $state(false);
  let copyError = $state(false);

  const isEn = $derived(context.localeCode === 'en');
  const copy = $derived(getLandingCopy(isEn));
  const quickstartCommand = 'git clone https://github.com/backrunner/oxitone.git && cd oxitone && pnpm install --frozen-lockfile && pnpm build && pnpm example';

  const href = (path: string) => resolveLocalizedHref(path, context);

  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(quickstartCommand);
      copied = true;
      copyError = false;
    } catch {
      copyError = true;
    }
  }
</script>

<div class="oxi-landing">
  <section class="oxi-hero" aria-labelledby="hero-title">
    <div class="hero-copy">
      <h1 id="hero-title">
        {copy.heroLine1}<br /><span>{copy.heroLine2}</span><span class="title-period">{copy.heroPeriod}</span>
      </h1>
      <p class="hero-intro">
        {copy.heroIntro1}<br />
        {copy.heroIntro2Prefix}<strong>OXP 1.0</strong>{copy.heroIntro2Suffix}
      </p>
      <div class="hero-actions">
        <a class="oxi-button primary" href={href('/docs/getting-started')}>
          {context.t('home.primaryAction')} <ArrowRight size={18} />
        </a>
        <a class="oxi-button secondary" href={href('/docs/plugins/oxp')}>
          <Package size={17} /> {copy.exploreOxp}
        </a>
        <a class="oxi-button secondary" href={href('/docs')}>
          <BookOpen size={17} /> {copy.readDocs}
        </a>
      </div>
      <div class="install-command">
        <Terminal size={15} />
        <code>{quickstartCommand}</code>
        <button onclick={copyCommand} aria-label={copied ? copy.copiedLabel : copy.copyLabel}>
          {#if copied}<Check size={15} />{:else}<Copy size={15} />{/if}
        </button>
      </div>
      <span class="copy-feedback" aria-live="polite">{copyError ? copy.copyError : copied ? copy.copyDone : ''}</span>
    </div>
    <figure class="hero-art">
      <div class="hero-studio-frame">
        <img class="studio-shot-light" src="/screenshots/preview-light.png" alt={copy.sceneAlt} width="1440" height="920" fetchpriority="high" />
        <img class="studio-shot-dark" src="/screenshots/preview-dark.png" alt={copy.sceneAlt} width="1440" height="920" fetchpriority="high" />
      </div>
      <figcaption>{copy.sceneCaption}</figcaption>
    </figure>
  </section>

  <div class="platform-ribbon">
    <span>{copy.ribbonTagline}</span>
    <div>
      <span>TypeScript</span>
      <span>Rust DSP</span>
      <span class="ribbon-sep" aria-hidden="true">◎</span>
      <span>OXP 1.0</span>
      <span>GPUI DAW</span>
      <span>CoreAudio</span>
      <span>WebAssembly</span>
    </div>
  </div>

  <section class="features-section" aria-labelledby="features-title">
    <div class="section-heading">
      <div>
        <p class="eyebrow">{copy.featuresEyebrow}</p>
        <h2 id="features-title">{copy.featuresTitle}</h2>
      </div>
      <a class="text-link" href={href('/docs/getting-started/concepts')}>
        {copy.howItWorks} <ArrowUpRight size={16} />
      </a>
    </div>
    <div class="feature-grid">
      {#each copy.features as feature}
        <a href={href(feature.href)} class="feature-card {feature.tone}">
          <div class="feature-top">
            <span class="feature-icon"><feature.icon size={23} strokeWidth={1.7} /></span>
            <span class="feature-number">{feature.number}</span>
          </div>
          <h3>{feature.title}</h3>
          <p>{feature.text}</p>
          <span class="feature-link">{feature.label}<ArrowRight size={16} /></span>
        </a>
      {/each}
    </div>
  </section>

  <section class="story-section" aria-labelledby="story-title">
    <div class="story-description">
      <p class="eyebrow">{copy.storyEyebrow}</p>
      <h2 id="story-title">{copy.storyTitle1}<br />{copy.storyTitle2}</h2>
      <p>{copy.storyDesc1}<br />{copy.storyDesc2}</p>
      <a class="text-link" href={href('/docs/getting-started')}>
        {copy.storyCta} <ArrowRight size={17} />
      </a>
      <div class="story-mini-note"><GitBranch size={17} /> {copy.storyMiniNote}</div>
    </div>
    <div class="example-workbench">
      <div class="workbench-bar">
        <div class="window-dots" aria-hidden="true"><i></i><i></i><i></i></div>
        <span>{copy.examples[example].file}</span>
        <Braces size={15} />
      </div>
      <div class="example-tabs" aria-label={copy.examplesAria}>
        {#each copy.examples as item, i}
          <button aria-pressed={example === i} onclick={() => (example = i)}>{item.label}</button>
        {/each}
      </div>
      <div class="example-code" aria-live="polite">
        <p class="code-caption">{copy.examples[example].title}</p>
        <pre><code>{#each copy.examples[example].lines as line, i}<span class:comment={line.startsWith('//')} class:keyword={line.startsWith('import ') || line.startsWith('const ') || line.startsWith('await ')}><em aria-hidden="true">{i + 1}</em>{line || ' '}</span>{/each}</code></pre>
      </div>
      <div class="example-readout">
        <span class="readout-dot" aria-hidden="true"></span>
        <div>
          <span>{copy.examples[example].tag}</span>
          <p>{copy.examples[example].readout}</p>
        </div>
      </div>
    </div>
  </section>

  <section class="tool-section" aria-labelledby="tools-title">
    <div class="tool-heading"><Sliders size={21} /><p class="eyebrow">{copy.toolsEyebrow}</p></div>
    <div class="tool-content">
      <div>
        <h2 id="tools-title">{copy.toolsTitle1}<br />{copy.toolsTitle2}</h2>
        <p>{copy.toolsDesc}</p>
        <a class="oxi-button secondary" href={href('/docs/studio/preview')}>
          {copy.toolsCta} <ArrowUpRight size={17} />
        </a>
      </div>
      <div class="tool-list">
        {#each copy.tools as item, i}
          <div>
            <span>0{i + 1}</span>
            <div>
              <h3>{item[0]}</h3>
              <p>{item[1]}</p>
            </div>
            <ArrowUpRight size={16} />
          </div>
        {/each}
      </div>
    </div>
  </section>

  <section class="reading-section" aria-labelledby="reading-title">
    <div class="section-heading">
      <div>
        <p class="eyebrow">{copy.readingEyebrow}</p>
        <h2 id="reading-title">{copy.readingTitle}</h2>
      </div>
    </div>
    <div class="reading-grid">
      {#each copy.paths as path}
        <a href={href(path.href)}>
          <path.icon size={22} strokeWidth={1.7} />
          <h3>{path.title}</h3>
          <p>{path.text}</p>
          <span>{path.label}<ArrowRight size={16} /></span>
        </a>
      {/each}
    </div>
  </section>

  <section class="closing-note">
    <span aria-hidden="true">◎</span>
    <p>{copy.closing1}<br /><strong>{copy.closing2}</strong></p>
    <a href={href('/docs/getting-started')}>{copy.closingCta} <ArrowRight size={17} /></a>
  </section>
</div>
