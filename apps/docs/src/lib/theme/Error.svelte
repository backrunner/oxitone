<script lang="ts">
  import { RootLayout } from 'svedocs/theme';
  import { createThemeContext, resolveLocaleCodeFromPath, resolveLocalizedHref } from 'svedocs/theme/headless';
  import type { SvedocsErrorProps } from 'svedocs/theme/types';
  import { ArrowLeft, ArrowUpRight, BookOpen, Search } from '@lucide/svelte';

  let { status = 500, path = '', config, pages = [], tree = [], search = [], loadSearch, themeComponents = {} }: SvedocsErrorProps = $props();
  const context = $derived(
    createThemeContext({ config, pages, tree, search, loadSearch, localeCode: resolveLocaleCodeFromPath(path, config) })
  );
  const title = $derived(context.t(status === 404 ? 'error.notFound.title' : 'error.generic.title'));
  const detail = $derived(context.t(status === 404 ? 'error.notFound.description' : 'error.generic.description'));
  const links = $derived([
    { href: '/docs/getting-started', title: context.t('oxi.error.link.start.title'), detail: context.t('oxi.error.link.start.detail') },
    { href: '/docs/plugins/oxp', title: context.t('oxi.error.link.oxp.title'), detail: context.t('oxi.error.link.oxp.detail') },
    { href: '/docs/reference', title: context.t('oxi.error.link.reference.title'), detail: context.t('oxi.error.link.reference.detail') }
  ]);
</script>

<RootLayout
  {context}
  {config}
  {pages}
  {tree}
  {search}
  {loadSearch}
  {themeComponents}
  headTitle={`${status} · ${title} | Oxitone`}
  headDescription={detail}
  headRobots="noindex, follow"
  mobileTree={context.tree}
  mobileCurrentPath={path}
>
  <svelte:fragment slot="background">
    <div class="oxi-atmosphere"><div class="oxi-pattern"></div></div>
  </svelte:fragment>
  <main id="content" class="oxi-error">
    <div class="oxi-error-story">
      <div class="oxi-error-copy">
        <p class="oxi-error-label">{status} / {status === 404 ? 'PAGE NOT FOUND' : 'SOMETHING WENT WRONG'}</p>
        <h1>{title}</h1>
        <p class="oxi-error-description">{detail}</p>
        <div class="oxi-error-actions">
          <a class="oxi-error-primary" href={resolveLocalizedHref('/docs', context)}>
            <BookOpen size={18} />{context.t('error.docs')}
          </a>
          <a href={resolveLocalizedHref('/', context)}>
            <ArrowLeft size={17} />{context.t('error.home')}
          </a>
        </div>
        <button class="oxi-error-search" onclick={() => window.dispatchEvent(new CustomEvent('svedocs:open-search'))}>
          <Search size={18} /><span>{context.t('oxi.error.search')}</span><ArrowUpRight size={17} />
        </button>
      </div>
      <div class="oxi-error-art" aria-hidden="true">
        <span class="oxi-error-number">{status}</span>
        <div class="oxi-error-sheet"><span></span><span></span><span></span><span></span></div>
        <img src="/brand/oxitone-app-icon.png" alt="" width="320" height="320" />
      </div>
    </div>
    <nav class="oxi-error-links" aria-label={context.t('oxi.error.explore')}>
      {#each links as link}
        <a href={resolveLocalizedHref(link.href, context)}>
          <span><strong>{link.title}</strong><small>{link.detail}</small></span>
          <ArrowUpRight size={19} />
        </a>
      {/each}
    </nav>
  </main>
</RootLayout>
