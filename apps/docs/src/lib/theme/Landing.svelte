<script lang="ts">
  import { ArrowRight, Check, Copy, Terminal } from '@lucide/svelte';
  import { resolveLocalizedHref } from 'svedocs/theme/headless';
  import type { SvedocsThemeContext } from 'svedocs/theme/types';
  import { getLandingCopy } from './landing-copy.ts';

  let { context }: { context: SvedocsThemeContext } = $props();
  let example = $state(0);
  let copied = $state(false);
  let copyError = $state(false);

  const isEn = $derived(context.localeCode === 'en');
  const copy = $derived(getLandingCopy(isEn));
  const cloneCommand = 'git clone https://github.com/backrunner/oxitone.git';

  const href = (path: string) => resolveLocalizedHref(path, context);

  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(cloneCommand);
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
      <p class="hero-intro">{copy.heroIntro}</p>
      <div class="hero-actions">
        <a class="oxi-button primary" href={href('/docs/getting-started')}>
          {context.t('home.primaryAction')} <ArrowRight size={17} />
        </a>
        <a class="oxi-button secondary" href={href('/docs')}>
          {copy.readDocs}
        </a>
      </div>
      <div class="install-command">
        <Terminal size={14} />
        <code>{cloneCommand}</code>
        <button onclick={copyCommand} aria-label={copied ? copy.copiedLabel : copy.copyLabel}>
          {#if copied}<Check size={14} />{:else}<Copy size={14} />{/if}
        </button>
      </div>
      <span class="copy-feedback" aria-live="polite">{copyError ? copy.copyError : copied ? copy.copyDone : ''}</span>
    </div>
    <div class="hero-art">
      <div class="hero-studio-frame">
        <img class="studio-shot-light" src="/screenshots/preview-light.png" alt={copy.sceneAlt} width="1440" height="920" fetchpriority="high" />
        <img class="studio-shot-dark" src="/screenshots/preview-dark.png" alt={copy.sceneAlt} width="1440" height="920" fetchpriority="high" />
      </div>
    </div>
  </section>

  <section class="features-section" aria-labelledby="features-title">
    <h2 id="features-title" class="section-title">{copy.featuresTitle}</h2>
    <div class="feature-grid">
      {#each copy.features as feature}
        <a href={href(feature.href)} class="feature-card {feature.tone}">
          <span class="feature-icon"><feature.icon size={21} strokeWidth={1.75} /></span>
          <h3>{feature.title}</h3>
          <p>{feature.text}</p>
          <span class="feature-link">{feature.label}<ArrowRight size={15} /></span>
        </a>
      {/each}
    </div>
  </section>

  <section class="story-section" aria-labelledby="workflow-title">
    <div class="story-description">
      <h2 id="workflow-title">{copy.workflowTitle}</h2>
      <p>{copy.workflowDesc}</p>
      <a class="text-link" href={href('/docs/reference/api')}>
        {copy.workflowCta} <ArrowRight size={16} />
      </a>
    </div>
    <div class="example-workbench">
      <div class="example-tabs" aria-label={copy.examplesAria}>
        {#each copy.examples as item, i}
          <button aria-pressed={example === i} onclick={() => (example = i)}>{item.label}</button>
        {/each}
      </div>
      <div class="example-code" aria-live="polite">
        <pre><code>{#each copy.examples[example].lines as line, i}<span class:comment={line.startsWith('//')} class:keyword={line.startsWith('import ') || line.startsWith('const ') || line.startsWith('await ')}><em aria-hidden="true">{i + 1}</em>{line || ' '}</span>{/each}</code></pre>
      </div>
    </div>
  </section>

  <section class="tool-section" aria-labelledby="daw-title">
    <div class="tool-content">
      <div>
        <h2 id="daw-title">{copy.dawTitle}</h2>
        <p>{copy.dawDesc}</p>
        <a class="oxi-button secondary" href={href('/docs/studio/preview')}>
          {copy.dawCta} <ArrowRight size={16} />
        </a>
      </div>
      <ul class="tool-list">
        {#each copy.dawItems as item}
          <li>
            <h3>{item[0]}</h3>
            <p>{item[1]}</p>
          </li>
        {/each}
      </ul>
    </div>
  </section>
</div>
