<script lang="ts">
  import type { SvedocsFooterProps } from 'svedocs/theme/types';
  import { resolveLocalizedHref } from 'svedocs/theme/headless';
  let { context }: SvedocsFooterProps = $props();
</script>

<footer class="oxi-footer">
  <div class="footer-brand">
    <span>oxitone</span>
    <p>{context.t('oxi.footer.tagline')}</p>
  </div>
  <nav aria-label={context.t('nav.footer')}>
    <a href={resolveLocalizedHref('/docs', context)}>{context.t('oxi.footer.docs')}</a>
    <a href={resolveLocalizedHref('/docs/plugins/oxp', context)}>{context.t('oxi.footer.oxp')}</a>
    <a href={resolveLocalizedHref('/docs/studio/preview', context)}>{context.t('oxi.footer.studio')}</a>
    <a href={resolveLocalizedHref('/brand', context)}>{context.t('oxi.footer.brand')}</a>
    <a href={resolveLocalizedHref('/docs/project/contributing', context)}>{context.t('oxi.footer.contribute')}</a>
    <a href="https://github.com/backrunner/oxitone">GitHub ↗</a>
  </nav>
  <div class="footer-bottom">
    <span>Oxitone · MPL-2.0 Open Source</span>
    <span>Built with Svelte &amp; svedocs</span>
  </div>
</footer>
