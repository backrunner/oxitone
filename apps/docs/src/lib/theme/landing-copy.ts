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
      heroIntro1: 'Write notes, synths, samples, and automation in TypeScript. Rust compiles the graph and runs realtime playback, WAV export, and MIDI export.',
      heroIntro2Prefix: 'Ship standalone ',
      heroIntro2Suffix: ' plugins and edit live in the native macOS GPUI DAW.',
      readDocs: 'Read the docs',
      exploreOxp: 'OXP 1.0 Plugins',
      copyLabel: 'Copy quickstart command',
      copiedLabel: 'Quickstart command copied',
      copyError: 'Select the command above and copy it manually.',
      copyDone: 'Copied. Run it in your terminal to build and render the offline example.',
      sceneAlt: 'Oxitone native preview displaying transport controls, the Midnight Circuit playlist, piano roll, and mixer.',
      sceneCaption: 'Midnight Circuit open in the native GPUI preview',
      ribbonTagline: 'TYPESCRIPT AUTHORING · RUST REALTIME DSP · NO JS IN THE AUDIO CALLBACK',
      featuresEyebrow: 'ARCHITECTURE',
      featuresTitle: 'TypeScript describes the project. Rust runs the audio.',
      howItWorks: 'Read architecture',
      storyEyebrow: 'WORKFLOW',
      storyTitle1: 'From a short pattern',
      storyTitle2: 'to a full mix.',
      storyDesc1: 'Keep arrangements, patches, bus routing, and automation in readable TypeScript files.',
      storyDesc2: 'Rust compiles the graph, loads OXP plugins, and drives CoreAudio or WebAssembly without blocking the audio callback.',
      storyCta: 'Render your first WAV',
      storyMiniNote: 'Identical WAV and MIDI bytes across Node 24, Bun, Deno, and Wasm.',
      examplesAria: 'Oxitone code examples',
      toolsEyebrow: 'NATIVE DAW',
      toolsTitle1: 'Edit in the DAW,',
      toolsTitle2: 'save clean TypeScript.',
      toolsDesc: 'The macOS GPUI app reads your project directly. Changes in the playlist, piano roll, mixer, and plugin panels update your TypeScript draft and write back cleanly on Save.',
      toolsCta: 'Native Preview & DAW guide',
      readingEyebrow: 'DOCUMENTATION',
      readingTitle: 'Pick where to start.',
      closing1: 'Want to hear it locally?',
      closing2: 'Clone the repo and run the offline example.',
      closingCta: 'Open quick start',
      examples: [
        {
          label: 'TypeScript Score',
          file: 'song.ts',
          title: 'Define a wavetable channel, add a pattern, and render a WAV file.',
          lines: [
            '// song.ts',
            'import { Pattern, Project, wavetable } from "oxitone";',
            '',
            'const project = new Project({ seed: 42 });',
            'const keys = project.addChannel({ instrument: wavetable({ oscA: { wave: "triangle" } }) });',
            'project.addTrack("Keys").use(keys)',
            '  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))',
            '  .at({ bar: 1 });',
            'await project.renderWav({ path: "phrase.wav", tailSeconds: 0.2 });'
          ],
          tag: 'ENGINE',
          readout: '48 kHz · 128 frames · Deterministic Rust DSP · No JS in audio callback'
        },
        {
          label: 'OXP 1.0 Plugins',
          file: 'oxitone.json',
          title: 'Declare project-local or global .oxp plugins and generate TypeScript types.',
          lines: [
            '// oxitone.json',
            '{',
            '  "entry": "src/song.ts",',
            '  "plugins": {',
            '    "dependencies": { "acme.gain": "./plugins/acme.gain.oxp" },',
            '    "searchPaths": ["./plugins", "@global"]',
            '  }',
            '}',
            '// oxitone oxp pack --format solid -o dist/acme.gain.oxp && oxitone oxp typegen'
          ],
          tag: 'OXP 1.0 / ABI V3',
          readout: 'Single-file OXP1 or *.oxp/ bundle · Multi-arch binaries · SHA-256 verified'
        },
        {
          label: 'DAW <=> Code',
          file: 'mix.ts',
          title: 'Write effects and automation in code, then tweak interactively in GPUI.',
          lines: [
            '// mix.ts',
            'import { Project, effect, createAutomationNamespace } from "oxitone";',
            '',
            'const project = new Project().setTempo(140);',
            'const bus = project.addMixerChannel({',
            '  name: "Chords",',
            '  inserts: [effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }), effect("spreader")]',
            '});',
            'bus.automate("insert.0.parameter.cutoffHz", createAutomationNamespace().sine({ periodBeats: 1 }));'
          ],
          tag: 'NATIVE DAW',
          readout: 'oxitone daw mix.ts · Live reload · Shared Undo/Redo · VS Code sync'
        }
      ],
      features: [
        {
          icon: Cpu,
          number: '01',
          title: 'Realtime Rust Engine',
          text: 'TypeScript builds versioned project snapshots; Rust handles graph compilation, CoreAudio I/O, WAV rendering, and MIDI export with allocation-free audio blocks.',
          href: '/docs/getting-started/concepts',
          label: 'Architecture guide',
          tone: 'mint'
        },
        {
          icon: Package,
          number: '02',
          title: 'OXP 1.0 & Plugin ABI v3',
          text: 'All 52 built-ins and third-party Rust or C plugins implement the same ABI v3 contract. Package plugins as single-file OXP1 archives or directory bundles.',
          href: '/docs/plugins/oxp',
          label: 'OXP 1.0 guide',
          tone: 'slate'
        },
        {
          icon: Layers,
          number: '03',
          title: 'GPUI DAW & WebAssembly',
          text: 'Edit arrangements, mixer channels, and plugin panels in the native macOS app, or run the same Rust DSP engine in browsers through @oxitone/web.',
          href: '/docs/studio/preview',
          label: 'DAW & Web docs',
          tone: 'warm'
        }
      ],
      tools: [
        ['Playlist & Piano Roll', 'Beat-accurate clip placement · Velocity and pitch lanes · Live reload'],
        ['Mixer, Sends & Sidechain', 'Pre/post-fader bus sends · 40 built-in stereo effects · Output scopes'],
        ['Plugin Panels', 'Declarative GPUI panels for built-ins, .oxp ui/panel.json, and VST3 capture'],
        ['Source Sync & VS Code', 'Bidirectional DAW <=> Code editing · Conflict review · Atomic save']
      ],
      paths: [
        { icon: BookOpen, title: 'Quick Start', text: 'Build the workspace and render your first wavetable phrase.', href: '/docs/getting-started', label: 'Get started' },
        { icon: AudioWaveform, title: 'Plugins & OXP', text: 'ABI v3 SDK, .oxp packaging, oxitone.json resolution, and panel UI.', href: '/docs/plugins', label: 'Plugin docs' },
        { icon: Braces, title: 'Reference', text: 'Core TypeScript API, 40 built-in effects, CLI commands, and migrations.', href: '/docs/reference', label: 'Browse reference' }
      ]
    };
  }

  return {
    heroLine1: '用代码，',
    heroLine2: '创作声音',
    heroPeriod: '。',
    heroIntro1: '用 TypeScript 描述音符、合成器、采样与自动化，由 Rust 实时音频引擎负责编译、回放以及 WAV 和 MIDI 导出。',
    heroIntro2Prefix: '支持独立打包 ',
    heroIntro2Suffix: ' 插件，也可在 macOS 原生 GPUI DAW 中直接编辑源码。',
    readDocs: '阅读文档',
    exploreOxp: 'OXP 1.0 插件',
    copyLabel: '复制快速开始命令',
    copiedLabel: '已复制快速开始命令',
    copyError: '请选中上方命令手动复制。',
    copyDone: '已复制，在终端运行即可构建并渲染离线示例。',
    sceneAlt: 'Oxitone 原生预览界面，展示走带控制、Midnight Circuit 编曲轨道、钢琴卷帘与混音台。',
    sceneCaption: 'Midnight Circuit 运行于 Oxitone 原生 GPUI 界面',
    ribbonTagline: 'TYPESCRIPT 编曲 · RUST 实时音频引擎 · 音频回调零 JAVASCRIPT',
    featuresEyebrow: '核心架构',
    featuresTitle: 'TypeScript 负责编曲描述，Rust 负责实时音频',
    howItWorks: '查看架构说明',
    storyEyebrow: '工作流',
    storyTitle1: '从几行乐句，',
    storyTitle2: '到完整混音工程。',
    storyDesc1: '轨道编排、合成器音色、总线路由和自动化曲线都保存在清晰的 TypeScript 文件里。',
    storyDesc2: 'Rust 引擎负责编译音频图、加载 OXP 插件，并驱动 CoreAudio 或 WebAssembly 无阻塞输出。',
    storyCta: '渲染第一段 WAV',
    storyMiniNote: '在 Node 24、Bun、Deno 和浏览器 Wasm 下输出逐字节一致的 WAV 与 MIDI。',
    examplesAria: 'Oxitone 代码示例',
    toolsEyebrow: '原生 DAW',
    toolsTitle1: '在界面里编辑，',
    toolsTitle2: '保存就是 TypeScript 源码。',
    toolsDesc: 'macOS 原生 GPUI 应用直接读写你的工程代码。在播放列表、钢琴卷帘、混音台或插件面板中的改动会实时同步到源码草稿，保存时自动写回文件。',
    toolsCta: '查看原生 DAW 指南',
    readingEyebrow: '文档入口',
    readingTitle: '按你的需要直接开始。',
    closing1: '想在本地试听一下效果？',
    closing2: '检出仓库，运行离线示例即可生成第一段音频。',
    closingCta: '打开快速开始',
    examples: [
      {
        label: 'TypeScript 编曲',
        file: 'song.ts',
        title: '创建波表合成器通道、写入乐句，并离线渲染 WAV 文件。',
        lines: [
          '// song.ts',
          'import { Pattern, Project, wavetable } from "oxitone";',
          '',
          'const project = new Project({ seed: 42 });',
          'const keys = project.addChannel({ instrument: wavetable({ oscA: { wave: "triangle" } }) });',
          'project.addTrack("Keys").use(keys)',
          '  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))',
          '  .at({ bar: 1 });',
          'await project.renderWav({ path: "phrase.wav", tailSeconds: 0.2 });'
        ],
        tag: '音频引擎',
        readout: '48 kHz · 128 帧 · 确定性 Rust DSP · 回调线程无内存分配 / 无 JS'
      },
      {
        label: 'OXP 1.0 插件',
        file: 'oxitone.json',
        title: '在 oxitone.json 中声明项目内或全局 .oxp 插件，并生成 TypeScript 类型定义。',
        lines: [
          '// oxitone.json',
          '{',
          '  "entry": "src/song.ts",',
          '  "plugins": {',
          '    "dependencies": { "acme.gain": "./plugins/acme.gain.oxp" },',
          '    "searchPaths": ["./plugins", "@global"]',
          '  }',
          '}',
          '// oxitone oxp pack --format solid -o dist/acme.gain.oxp && oxitone oxp typegen'
        ],
        tag: 'OXP 1.0 / ABI V3',
        readout: '单文件 OXP1 或 *.oxp/ 目录包 · 多架构二进制 · SHA-256 校验'
      },
      {
        label: 'DAW 双向同步',
        file: 'mix.ts',
        title: '在代码里配置效果链和自动化，在 GPUI 原生界面中实时监听和微调。',
        lines: [
          '// mix.ts',
          'import { Project, effect, createAutomationNamespace } from "oxitone";',
          '',
          'const project = new Project().setTempo(140);',
          'const bus = project.addMixerChannel({',
          '  name: "Chords",',
          '  inserts: [effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }), effect("spreader")]',
          '});',
          'bus.automate("insert.0.parameter.cutoffHz", createAutomationNamespace().sine({ periodBeats: 1 }));'
        ],
        tag: '原生 DAW',
        readout: 'oxitone daw mix.ts · 播放时热更新 · 共享撤销历史 · VS Code 联动'
      }
    ],
    features: [
      {
        icon: Cpu,
        number: '01',
        title: 'Rust 实时音频引擎',
        text: 'TypeScript 只负责生成结构化项目快照，Rust 接管音频图编译、CoreAudio 回放、WAV 渲染与 MIDI 导出，回调线程无锁、无堆分配。',
        href: '/docs/getting-started/concepts',
        label: '阅读架构说明',
        tone: 'mint'
      },
      {
        icon: Package,
        number: '02',
        title: 'OXP 1.0 与统一 ABI v3',
        text: '全部 52 款内置插件与第三方 Rust/C 插件共用同一套 ABI v3 接口，可打包为单文件 OXP1 或目录包跨架构分发。',
        href: '/docs/plugins/oxp',
        label: '阅读 OXP 1.0 文档',
        tone: 'slate'
      },
      {
        icon: Sliders,
        number: '03',
        title: '原生 GPUI DAW 与 Wasm',
        text: '在 macOS 原生应用里直接编辑轨道、混音台和插件面板，也可以把同一套 Rust DSP 编译成 WebAssembly 在浏览器中运行。',
        href: '/docs/studio/preview',
        label: '查看 DAW 与 Web 文档',
        tone: 'warm'
      }
    ],
    tools: [
      ['播放列表与钢琴卷帘', '按拍精确编辑片段 · 力度与音高调整 · 保存即时热更新'],
      ['混音台、发送与侧链', '推子前/后总线发送 · 40 款内置立体声效果器 · 实时输出示波器'],
      ['声明式插件面板', '内置面板、.oxp 内嵌 ui/panel.json 与 VST3 参数捕获'],
      ['源码同步与 VS Code 扩展', 'DAW <=> Code 双向编辑 · 变更冲突检查 · 带恢复日志的原子保存']
    ],
    paths: [
      { icon: BookOpen, title: '快速开始', text: '准备环境、构建工作区并渲染第一段波表合成器音频。', href: '/docs/getting-started', label: '开始上手' },
      { icon: AudioWaveform, title: '插件与 OXP', text: 'ABI v3 接口、.oxp 打包分发、oxitone.json 解析与面板 UI。', href: '/docs/plugins', label: '阅读插件文档' },
      { icon: Braces, title: '参考手册', text: '核心 SDK 接口、40 款效果器列表、CLI 命令与迁移说明。', href: '/docs/reference', label: '查阅参考' }
    ]
  };
}
