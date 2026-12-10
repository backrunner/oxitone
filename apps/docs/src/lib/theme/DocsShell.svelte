<script lang="ts">
  import { Article, TableOfContents } from 'svedocs/theme';
  import type { SvedocsDocsShellProps } from 'svedocs/theme/types';
  import { normalizePath, resolveLocalizedHref } from 'svedocs/theme/headless';
  import { AudioLines, ArrowUpRight } from '@lucide/svelte';
  import Sidebar from './Sidebar.svelte';

  const QUICK_START_SCOPE = '/docs/getting-started';

  let { page, navigationTree = [], content, context, tocController, themeComponents = {} }: SvedocsDocsShellProps = $props();
  let sidebarEl: HTMLElement | undefined = $state();
  const sourceUrl = $derived(
    typeof page.frontmatter.source === 'string'
      ? `https://github.com/backrunner/oxitone/blob/main/${page.frontmatter.source}`
      : undefined
  );
  const quickStartHref = $derived(resolveLocalizedHref(QUICK_START_SCOPE, context));
  const showQuickStartNote = $derived.by(() => {
    const scopePath = normalizePath(page.scopePath);
    return scopePath === '/docs';
  });

  $effect(() => {
    const scroller = sidebarEl;
    const _key = `${page.routePath}:${showQuickStartNote}`;
    if (!scroller || typeof window === 'undefined') return;
    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    const supportsScrollTimeline =
      typeof CSS !== 'undefined' &&
      CSS.supports('animation-timeline', '--oxi-sidebar-scroll') &&
      CSS.supports('timeline-scope', '--oxi-sidebar-scroll');
    let observer: IntersectionObserver | undefined;
    let start: HTMLDivElement | undefined;
    let end: HTMLDivElement | undefined;

    const teardown = () => {
      observer?.disconnect();
      observer = undefined;
      start?.remove();
      end?.remove();
      start = undefined;
      end = undefined;
      scroller.classList.remove('more-start', 'more-end');
    };

    const sync = () => {
      teardown();
      if (supportsScrollTimeline && !reducedMotion.matches) return;
      start = document.createElement('div');
      end = document.createElement('div');
      start.setAttribute('aria-hidden', 'true');
      end.setAttribute('aria-hidden', 'true');
      start.style.cssText = 'min-inline-size: 1px; min-block-size: 1px; margin-block-end: -1px; pointer-events: none;';
      end.style.cssText = 'min-inline-size: 1px; min-block-size: 1px; margin-block-start: -1px; pointer-events: none;';
      scroller.prepend(start);
      scroller.append(end);
      observer = new IntersectionObserver(
        (entries) => {
          for (const { target, isIntersecting } of entries) {
            scroller.classList.toggle(target === start ? 'more-start' : 'more-end', !isIntersecting);
          }
        },
        { root: scroller, rootMargin: '1px' }
      );
      observer.observe(start);
      observer.observe(end);
    };

    sync();
    reducedMotion.addEventListener('change', sync);
    return () => {
      reducedMotion.removeEventListener('change', sync);
      teardown();
    };
  });
</script>

<div class="oxi-docs-shell">
  <div class="oxi-docs-sidebar-frame">
    <aside class="oxi-docs-sidebar" bind:this={sidebarEl} aria-label={context.t('nav.documentation')}>
      <a class="sidebar-home" href={resolveLocalizedHref('/docs', context)}>
        <AudioLines size={17} /> {context.t('oxi.handbook')} <span>0.1</span>
      </a>
      <nav><Sidebar items={navigationTree} currentPath={page.routePath} /></nav>
      {#if showQuickStartNote}
        <a class="sidebar-note" href={quickStartHref}>
          <span aria-hidden="true">◎</span> {context.t('oxi.firstTrack')} <ArrowUpRight size={14} />
        </a>
      {/if}
    </aside>
  </div>
  <main id="content" class="oxi-docs-main">
    <Article {page} {content} {context} {themeComponents} framed={false} />
    {#if sourceUrl}
      <a class="oxi-source-link" href={sourceUrl}>{context.t('oxi.editSource')} <ArrowUpRight size={14} /></a>
    {/if}
  </main>
  <div class="oxi-docs-toc"><TableOfContents {page} controller={tocController} {context} /></div>
</div>
