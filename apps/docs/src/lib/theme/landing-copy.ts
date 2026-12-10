import { AudioWaveform, BookOpen, Braces, Cpu, Layers, Package, Sliders } from '@lucide/svelte';

export interface LandingExample {
  label: string;
  file: string;
  title: string;
  lines: string[];
  tag: string;
  readout: string;
}

export interface LandingFeature {
  icon: typeof Cpu;
  number: string;
  title: string;
  text: string;
  href: string;
  label: string;
  tone: 'mint' | 'slate' | 'warm';
}

export interface LandingPath {
  icon: typeof BookOpen;
  title: string;
  text: string;
  href: string;
  label: string;
}

export interface LandingCopy {
  heroLine1: string;
  heroLine2: string;
  heroPeriod: string;
  heroIntro1: string;
  heroIntro2Prefix: string;
  heroIntro2Suffix: string;
  readDocs: string;
  exploreOxp: string;
  copyLabel: string;
  copiedLabel: string;
  copyError: string;
  copyDone: string;
  sceneAlt: string;
  sceneCaption: string;
  ribbonTagline: string;
  featuresEyebrow: string;
  featuresTitle: string;
  howItWorks: string;
  storyEyebrow: string;
  storyTitle1: string;
  storyTitle2: string;
  storyDesc1: string;
  storyDesc2: string;
  storyCta: string;
  storyMiniNote: string;
  examplesAria: string;
  toolsEyebrow: string;
  toolsTitle1: string;
  toolsTitle2: string;
  toolsDesc: string;
  toolsCta: string;
  readingEyebrow: string;
  readingTitle: string;
  closing1: string;
  closing2: string;
  closingCta: string;
  examples: LandingExample[];
  features: LandingFeature[];
  tools: [string, string][];
  paths: LandingPath[];
}

export function getLandingCopy(isEn: boolean): LandingCopy {
  if (isEn) {
    return {
      heroLine1: 'Code your',
      heroLine2: 'sound',
      heroPeriod: '.',
      heroIntro1: 'Declarative TypeScript authoring, backed by a deterministic Rust realtime audio engine.',
      heroIntro2Prefix: 'Write music, package standalone ',
      heroIntro2Suffix: ' plugins, and edit live in the native GPUI DAW.',
      readDocs: 'Read the docs',
      exploreOxp: 'OXP 1.0 Standard',
      copyLabel: 'Copy quickstart command',
      copiedLabel: 'Quickstart command copied',
      copyError: 'Select the command above and copy it manually.',
      copyDone: 'Command copied. Paste it in your terminal to render the offline example.',
      sceneAlt: 'Oxitone GPUI Studio showing transport controls, the Midnight Circuit arrangement playlist, piano roll, and channel mixer.',
      sceneCaption: 'Midnight Circuit running inside Oxitone GPUI Studio',
      ribbonTagline: 'ONE PERIOD. ONE ENGINE. ZERO JS IN THE AUDIO CALLBACK.',
      featuresEyebrow: 'ENGINEERED FOR SOUND & CODE',
      featuresTitle: 'Author in TypeScript, render in realtime Rust',
      howItWorks: 'See the architecture',
      storyEyebrow: 'DECLARATIVE SCORE. REALTIME DSP.',
      storyTitle1: 'From a pattern',
      storyTitle2: 'to a full mix.',
      storyDesc1: 'Notes, wavetables, samples, sends, and automation live in clean TypeScript.',
      storyDesc2: 'Rust compiles the graph, loads OXP plugins, and drives CoreAudio or WebAssembly with zero JS in the callback.',
      storyCta: 'Render your first track',
      storyMiniNote: 'Deterministic WAV & MIDI output across Node 24, Bun, Deno, and Wasm.',
      examplesAria: 'Oxitone authoring examples',
      toolsEyebrow: 'SOURCE-BACKED GPUI STUDIO',
      toolsTitle1: 'Edit in the DAW,',
      toolsTitle2: 'commit clean TypeScript.',
      toolsDesc: 'Playlist, Piano Roll, Mixer, Automation, and declarative plugin panels stay synchronized with your TypeScript files through journaled Undo/Redo.',
      toolsCta: 'Explore GPUI Studio',
      readingEyebrow: 'CHOOSE YOUR ENTRY POINT',
      readingTitle: 'Jump straight into the layer you need.',
      closing1: 'Your tracks deserve version control, deterministic renders, and native speed.',
      closing2: 'Start coding your sound today.',
      closingCta: 'Open the quick start',
      examples: [
        {
          label: 'TypeScript Score',
          file: 'song.ts',
          title: 'Build synths, patterns, and deterministic WAV renders in minutes.',
          lines: [
            '// song.ts — declarative score & wavetable synth',
            'import { Pattern, Project, wavetable } from "oxitone";',
            '',
            'const project = new Project({ seed: 42 });',
            'const keys = project.addChannel({ instrument: wavetable({ oscA: { wave: "triangle" } }) });',
            'project.addTrack("Keys").use(keys)',
            '  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))',
            '  .at({ bar: 1 });',
            'await project.renderWav({ path: "phrase.wav", tailSeconds: 0.2 });'
          ],
          tag: 'REALTIME ENGINE',
          readout: '48 kHz · 128 frames · Deterministic Rust DSP · Allocation-free callback'
        },
        {
          label: 'OXP 1.0 Plugins',
          file: 'oxitone.json',
          title: 'Package and resolve standalone ABI v3 instruments and effects like npm.',
          lines: [
            '// oxitone.json — project-local & global OXP resolution',
            '{',
            '  "entry": "src/song.ts",',
            '  "plugins": {',
            '    "dependencies": { "acme.gain": "./plugins/acme.gain.oxp" },',
            '    "searchPaths": ["./plugins", "@global"]',
            '  }',
            '}',
            '// CLI: oxitone oxp pack --format solid -o dist/acme.gain.oxp && oxitone oxp typegen'
          ],
          tag: 'OXP 1.0 / ABI V3',
          readout: 'Solid OXP1 or *.oxp/ bundle · Cross-arch targets · SHA-256 verified'
        },
        {
          label: 'DAW <=> Code',
          file: 'mix.ts',
          title: 'Automate effects in TypeScript and sculpt interactively in GPUI.',
          lines: [
            '// mix.ts — live watch & bidirectional source sync',
            'import { Project, effect, createAutomationNamespace } from "oxitone";',
            '',
            'const project = new Project().setTempo(140);',
            'const bus = project.addMixerChannel({',
            '  name: "Chords",',
            '  inserts: [effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }), effect("spreader")]',
            '});',
            'bus.automate("insert.0.parameter.cutoffHz", createAutomationNamespace().sine({ periodBeats: 1 }));'
          ],
          tag: 'GPUI STUDIO',
          readout: 'oxitone daw mix.ts · Live hot-swap · Journaled Undo/Redo · VS Code sync'
        }
      ],
      features: [
        {
          icon: Cpu,
          number: '01',
          title: 'Zero-JS Realtime Engine',
          text: 'TypeScript constructs versioned snapshots; Rust owns graph compilation, scheduling, CoreAudio I/O, offline WAV, and MIDI with lock-free realtime blocks.',
          href: '/docs/getting-started/concepts',
          label: 'Explore architecture',
          tone: 'mint'
        },
        {
          icon: Package,
          number: '02',
          title: 'OXP 1.0 & Unified ABI v3',
          text: 'All 52 built-ins and third-party Rust/C plugins share one ABI v3 contract. Ship single-file OXP1 archives or bundles with cross-arch binaries and typegen.',
          href: '/docs/plugins/oxp',
          label: 'Read OXP 1.0 guide',
          tone: 'slate'
        },
        {
          icon: Layers,
          number: '03',
          title: 'Native GPUI DAW & Wasm',
          text: 'Edit notes, automation, and plugin panels in the native macOS GPUI Studio—or compile the exact same Rust DSP to WebAssembly for browsers.',
          href: '/docs/studio/preview',
          label: 'Open Studio & Web docs',
          tone: 'warm'
        }
      ],
      tools: [
        ['Arrangement & Piano Roll', 'Beats-exact clip editing · Velocity & pitch lanes · Live hot-swap'],
        ['Mixer, Sends & Sidechain', 'Pre/post-fader buses · 40 built-in stereo effects · Live audio scopes'],
        ['Declarative Plugin UI', 'Native panels for built-ins, .oxp ui/panel.json, and VST3 capture'],
        ['Document Service & VS Code', 'Bidirectional DAW <=> Code edits · Conflict review · Journaled Save']
      ],
      paths: [
        { icon: BookOpen, title: 'New to Oxitone?', text: 'Build from checkout and render your first wavetable phrase.', href: '/docs/getting-started', label: 'Quick start' },
        { icon: AudioWaveform, title: 'Building plugins?', text: 'ABI v3 C/Rust SDK, OXP 1.0 packaging, and declarative UI.', href: '/docs/plugins', label: 'Plugins & OXP' },
        { icon: Braces, title: 'Looking up an API?', text: 'Core SDK, 40 effects, CLI commands, and migration notes.', href: '/docs/reference', label: 'Reference' }
      ]
    };
  }

  return {
    heroLine1: '用代码，',
    heroLine2: '编织声音',
    heroPeriod: '。',
    heroIntro1: '声明式 TypeScript 音乐编曲 SDK，搭配确定性 Rust 实时音频引擎。',
    heroIntro2Prefix: '自由编写乐句、打包独立 ',
    heroIntro2Suffix: ' 插件，并在原生 GPUI DAW 中双向实时编辑。',
    readDocs: '阅读文档',
    exploreOxp: 'OXP 1.0 标准',
    copyLabel: '复制快速开始命令',
    copiedLabel: '已复制快速开始命令',
    copyError: '请选中上方命令手动复制。',
    copyDone: '命令已复制，在终端运行即可构建并渲染离线示例。',
    sceneAlt: 'Oxitone 原生 GPUI 工作室界面，展示走带控制、Midnight Circuit 编曲轨道、钢琴卷帘与混音台。',
    sceneCaption: 'Midnight Circuit 运行于 Oxitone GPUI 原生工作室',
    ribbonTagline: '一个周期，一枚 O · 音频回调零 JAVASCRIPT。',
    featuresEyebrow: 'FOR SOUND DESIGNERS & ENGINEERS',
    featuresTitle: 'TypeScript 声明编曲，Rust 实时渲染',
    howItWorks: '了解架构设计',
    storyEyebrow: 'DECLARATIVE SCORE. REALTIME DSP.',
    storyTitle1: '从一段乐句，',
    storyTitle2: '到完整混音工程。',
    storyDesc1: '音符、波表合成器、采样、总线发送与自动化曲线都保持清晰可读的 TypeScript。',
    storyDesc2: 'Rust 负责编译音频图、加载 OXP 插件，并驱动 CoreAudio 或 WebAssembly 无阻塞输出。',
    storyCta: '渲染第一段音频',
    storyMiniNote: '在 Node 24、Bun、Deno 与浏览器 Wasm 间保持确定性 WAV 与 MIDI 输出。',
    examplesAria: 'Oxitone 代码示例',
    toolsEyebrow: 'SOURCE-BACKED GPUI STUDIO',
    toolsTitle1: '在 DAW 中推拉微调，',
    toolsTitle2: '直接落盘为干净源码。',
    toolsDesc: '编曲播放列表、钢琴卷帘、混音台、自动化曲线与声明式插件面板与你的 TypeScript 工程双向同步，共享日志化撤销与重做。',
    toolsCta: '探索 GPUI 工作室',
    readingEyebrow: 'FIND YOUR NEXT CHAPTER',
    readingTitle: '从你关心的层次，开始阅读。',
    closing1: '你的音乐工程值得版本控制、位级复现与原生实时性能。',
    closing2: '现在就开始 Code your sound。',
    closingCta: '打开快速开始指南',
    examples: [
      {
        label: 'TypeScript 编曲',
        file: 'song.ts',
        title: '几行声明式代码构建波表合成器、乐句与确定性 WAV 渲染。',
        lines: [
          '// song.ts — 声明式乐句与波表合成器',
          'import { Pattern, Project, wavetable } from "oxitone";',
          '',
          'const project = new Project({ seed: 42 });',
          'const keys = project.addChannel({ instrument: wavetable({ oscA: { wave: "triangle" } }) });',
          'project.addTrack("Keys").use(keys)',
          '  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))',
          '  .at({ bar: 1 });',
          'await project.renderWav({ path: "phrase.wav", tailSeconds: 0.2 });'
        ],
        tag: '实时音频引擎',
        readout: '48 kHz · 128 帧 · 确定性 Rust DSP · 音频回调零分配 / 零 JS'
      },
      {
        label: 'OXP 1.0 插件',
        file: 'oxitone.json',
        title: '像管理 npm 包一样打包、校验并解析项目内与全局 .oxp 插件。',
        lines: [
          '// oxitone.json — 项目级与全局 OXP 插件解析',
          '{',
          '  "entry": "src/song.ts",',
          '  "plugins": {',
          '    "dependencies": { "acme.gain": "./plugins/acme.gain.oxp" },',
          '    "searchPaths": ["./plugins", "@global"]',
          '  }',
          '}',
          '// CLI: oxitone oxp pack --format solid -o dist/acme.gain.oxp && oxitone oxp typegen'
        ],
        tag: 'OXP 1.0 / ABI V3',
        readout: '固实 OXP1 或 *.oxp/ 目录包 · 跨架构分发 · SHA-256 完整性校验'
      },
      {
        label: 'DAW 双向同步',
        file: 'mix.ts',
        title: '在代码里编写自动化与效果链，在 GPUI 原生界面中实时塑形。',
        lines: [
          '// mix.ts — 热更新监听与 DAW <=> Code 双向同步',
          'import { Project, effect, createAutomationNamespace } from "oxitone";',
          '',
          'const project = new Project().setTempo(140);',
          'const bus = project.addMixerChannel({',
          '  name: "Chords",',
          '  inserts: [effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }), effect("spreader")]',
          '});',
          'bus.automate("insert.0.parameter.cutoffHz", createAutomationNamespace().sine({ periodBeats: 1 }));'
        ],
        tag: 'GPUI 工作室',
        readout: 'oxitone daw mix.ts · 播放中无中断热替换 · 共享撤销栈 · VS Code 联动'
      }
    ],
    features: [
      {
        icon: Cpu,
        number: '01',
        title: '零 JS 实时音频引擎',
        text: 'TypeScript 构造版本化项目快照，Rust 独占音频图编译、调度、CoreAudio I/O、离线 WAV 与 MIDI 导出，回调线程无锁无分配。',
        href: '/docs/getting-started/concepts',
        label: '了解引擎架构',
        tone: 'mint'
      },
      {
        icon: Package,
        number: '02',
        title: 'OXP 1.0 与统一 ABI v3',
        text: '52 款内置与第三方 Rust/C 插件全部基于统一 ABI v3；支持单文件 OXP1 与目录包格式、跨架构分发与自动 TypeScript 类型生成。',
        href: '/docs/plugins/oxp',
        label: '阅读 OXP 1.0 指南',
        tone: 'slate'
      },
      {
        icon: Sliders,
        number: '03',
        title: 'GPUI 原生 DAW 与 Wasm',
        text: '在原生 macOS GPUI 工作室中直观编辑钢琴卷帘、混音台与插件面板；同一套 Rust DSP 也可编译至 WebAssembly 在浏览器运行。',
        href: '/docs/studio/preview',
        label: '探索工作室与 Web',
        tone: 'warm'
      }
    ],
    tools: [
      ['编曲轨道与钢琴卷帘', '精确到拍的片段编排 · 力度与音高编辑 · 播放中热更新'],
      ['混音台、发送与侧链', '推子前/后总线发送 · 40 款立体声效果器 · 实时波形示波器'],
      ['声明式插件面板', '内置面板、.oxp 内嵌 ui/panel.json 与 VST3 状态捕获'],
      ['Document Service 与 VS Code', 'DAW <=> Code 双向同步 · 冲突审阅 · 日志化原子保存']
    ],
    paths: [
      { icon: BookOpen, title: '初次接触 Oxitone？', text: '从拉取源码构建到渲染第一段波表合成器音频。', href: '/docs/getting-started', label: '快速开始' },
      { icon: AudioWaveform, title: '开发或打包插件？', text: '统一 ABI v3 SDK、OXP 1.0 打包分发与声明式面板。', href: '/docs/plugins', label: '插件与 OXP' },
      { icon: Braces, title: '查阅完整接口？', text: '核心 SDK、40 款效果器目录、CLI 命令与迁移说明。', href: '/docs/reference', label: '参考手册' }
    ]
  };
}
