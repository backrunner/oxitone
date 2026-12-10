import { defineConfig } from 'svedocs/config';
import { oxiTables } from './src/lib/markdown/oxi-tables.ts';

const siteUrl = process.env.DOCS_SITE_URL ?? 'https://oxitone.alkinum.com';

export default defineConfig({
  site: {
    name: 'Oxitone',
    title: 'Oxitone — Code your sound.',
    description: '用 TypeScript 编写音乐工程，由 Rust 实时音频引擎执行编译、回放与导出。支持 OXP 1.0 插件、macOS 原生 DAW 与 WebAssembly。',
    url: siteUrl
  },
  content: { root: '.generated/content' },
  build: { mode: 'static' },
  markdown: { rehypePlugins: [oxiTables] },
  theme: {
    defaultMode: 'system',
    pageTransition: true,
    palette: { accent: '#096452', neutral: '#525a66' },
    fonts: {
      sans: '"Manrope Variable", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", system-ui, sans-serif',
      mono: '"SFMono-Regular", ui-monospace, Consolas, Menlo, monospace',
      display: '"Manrope Variable", "PingFang SC", "Hiragino Sans GB", sans-serif'
    },
    radius: '14px',
    codeTheme: { light: 'github-light', dark: 'github-dark' },
    code: { copyButton: true, lineNumbers: false, wrap: false },
    brand: { label: 'oxitone', href: '/', mark: false, logo: '/brand/oxitone-app-icon.png' },
    nav: [
      { label: '文档', labelKey: 'oxi.nav.docs', href: '/docs' },
      { label: '快速开始', labelKey: 'oxi.nav.start', href: '/docs/getting-started' },
      { label: 'OXP 插件', labelKey: 'oxi.nav.plugins', href: '/docs/plugins' },
      { label: '原生 DAW', labelKey: 'oxi.nav.studio', href: '/docs/studio' },
      { label: '参考手册', labelKey: 'oxi.nav.reference', href: '/docs/reference' }
    ],
    social: [{ label: 'GitHub', href: 'https://github.com/backrunner/oxitone', external: true }],
    footer: { text: 'Oxitone · MPL-2.0 Open Source' }
  },
  i18n: {
    defaultLocale: 'zh',
    locales: [
      { code: 'zh', label: '简体中文', hreflang: 'zh-CN' },
      { code: 'en', label: 'English', hreflang: 'en', ogLocale: 'en_US' }
    ],
    messages: {
      en: {
        'oxi.nav.docs': 'Docs',
        'oxi.nav.start': 'Quick Start',
        'oxi.nav.plugins': 'OXP Plugins',
        'oxi.nav.studio': 'Native DAW',
        'oxi.nav.reference': 'Reference',
        'oxi.brand.home': 'Oxitone home',
        'oxi.source': 'GitHub repository',
        'oxi.handbook': 'Documentation',
        'oxi.editSource': 'View or edit this page on GitHub',
        'oxi.footer.tagline': 'TypeScript audio authoring backed by a Rust realtime engine.',
        'oxi.footer.docs': 'Docs',
        'oxi.footer.oxp': 'OXP 1.0',
        'oxi.footer.studio': 'Native DAW',
        'oxi.footer.brand': 'Brand assets',
        'oxi.footer.contribute': 'Contributing',
        'oxi.error.search': 'Search docs, APIs, or OXP guides',
        'oxi.error.explore': 'Useful pages',
        'oxi.error.link.start.title': 'Quick start',
        'oxi.error.link.start.detail': 'Build from source and render your first WAV',
        'oxi.error.link.oxp.title': 'OXP 1.0 & ABI v3',
        'oxi.error.link.oxp.detail': 'Standalone plugins, packaging CLI, and oxitone.json',
        'oxi.error.link.reference.title': 'Reference',
        'oxi.error.link.reference.detail': 'TypeScript API, 40 effects, and migration notes',
        'home.primaryAction': 'Get started'
      },
      zh: {
        'oxi.nav.docs': '文档',
        'oxi.nav.start': '快速开始',
        'oxi.nav.plugins': 'OXP 插件',
        'oxi.nav.studio': '原生 DAW',
        'oxi.nav.reference': '参考手册',
        'oxi.brand.home': 'Oxitone 首页',
        'oxi.source': 'GitHub 源码',
        'oxi.handbook': 'Oxitone 文档',
        'oxi.editSource': '在 GitHub 查看或编辑本页',
        'oxi.footer.tagline': '用 TypeScript 写音乐工程，由 Rust 实时音频引擎执行。',
        'oxi.footer.docs': '文档',
        'oxi.footer.oxp': 'OXP 1.0',
        'oxi.footer.studio': '原生 DAW',
        'oxi.footer.brand': '品牌素材',
        'oxi.footer.contribute': '参与贡献',
        'oxi.error.search': '搜索文档、API 或 OXP 指南',
        'oxi.error.explore': '常用入口',
        'oxi.error.link.start.title': '快速开始',
        'oxi.error.link.start.detail': '从源码构建并渲染第一段 WAV',
        'oxi.error.link.oxp.title': 'OXP 1.0 与 ABI v3',
        'oxi.error.link.oxp.detail': '独立插件打包、CLI 工具链与 oxitone.json',
        'oxi.error.link.reference.title': '参考手册',
        'oxi.error.link.reference.detail': 'SDK 接口、40 款内置效果器与迁移说明',
        'search.placeholder': '搜索文档、API、OXP 插件…',
        'home.primaryAction': '快速开始',
        'nav.documentation': '文档导航',
        'nav.primary': '主导航',
        'nav.docs': '文档',
        'nav.footer': '页脚',
        'nav.social': '社区',
        'nav.mobile.open': '打开导航',
        'nav.mobile.close': '关闭导航',
        'nav.skipToContent': '跳到正文',
        'scope.group': '文档范围',
        'scope.locale': '语言',
        'scope.localeOptions': '选择语言',
        'scope.langShort': '语言',
        'search.trigger': '搜索',
        'search.dialog': '搜索文档',
        'search.close': '关闭搜索',
        'search.query': '搜索关键词',
        'search.results': '搜索结果',
        'search.loading': '正在搜索…',
        'search.loadingIndex': '正在载入搜索索引…',
        'search.indexError': '搜索索引加载失败，请重试。',
        'search.empty': '没有找到相关内容，试试其他关键词。',
        'search.failed': '搜索失败，请重试。',
        'search.requestError': '搜索返回错误 {status}。',
        'toc.label': '本页目录',
        'heading.anchor': '复制本节链接',
        'article.kind.doc': '文档',
        'article.kind.page': '页面',
        'article.breadcrumb': '当前位置',
        'article.updated': '更新于 {date}',
        'article.edit': '改进本页',
        'article.previous': '上一页',
        'article.next': '下一页',
        'code.copy': '复制代码',
        'code.copied': '已复制',
        'code.copyDiff': '复制差异',
        'tools.label': '阅读工具',
        'tools.backToTop': '返回顶部',
        'theme.switch': '切换为{mode}主题',
        'theme.light': '浅色',
        'theme.dark': '深色',
        'error.notFound.title': '找不到这个页面',
        'error.notFound.description': '这个链接可能已失效，或者对应文档已经移动位置。可以通过搜索或下面的入口继续浏览。',
        'error.generic.title': '页面暂时无法打开',
        'error.generic.description': '请刷新重试，或通过导航继续阅读。',
        'error.status': '错误 {status}',
        'error.home': '返回首页',
        'error.docs': '查看文档',
        'render.label': '显示异常',
        'render.title': '这部分内容暂时无法显示',
        'render.message': '你可以重试，或继续阅读其他内容。',
        'render.details': '错误详情',
        'render.tryAgain': '重试',
        'render.reload': '刷新页面',
        'render.docsHome': '文档首页'
      }
    }
  },
  search: { enabled: true, provider: 'local', scope: 'current' },
  ai: false,
  seo: {
    ogImage: false,
    sitemap: true,
    robots: true,
    defaultAuthor: 'Oxitone Contributors',
    defaultAuthorUrl: 'https://github.com/backrunner/oxitone',
    defaultAuthorType: 'Organization',
    head: {
      meta: [
        { name: 'theme-color', content: '#f4f6f9' }
      ],
      jsonLd: [
        {
          '@context': 'https://schema.org',
          '@type': 'SoftwareApplication',
          '@id': new URL('/#software', siteUrl).href,
          name: 'Oxitone',
          applicationCategory: 'MultimediaApplication',
          operatingSystem: 'macOS, WebAssembly',
          url: siteUrl,
          image: new URL('/brand/overview.png', siteUrl).href,
          sameAs: ['https://github.com/backrunner/oxitone']
        }
      ]
    }
  },
  checks: { assets: true, externalLinks: false, translations: true }
});
