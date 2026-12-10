import { Cpu, Layers, Package } from '@lucide/svelte';

export interface LandingExample {
  label: string;
  lines: string[];
}

export interface LandingFeature {
  icon: typeof Cpu;
  title: string;
  text: string;
  href: string;
  label: string;
  tone: 'mint' | 'slate' | 'warm';
}

export interface LandingCopy {
  heroLine1: string;
  heroLine2: string;
  heroPeriod: string;
  heroIntro: string;
  readDocs: string;
  copyLabel: string;
  copiedLabel: string;
  copyError: string;
  copyDone: string;
  sceneAlt: string;
  featuresTitle: string;
  workflowTitle: string;
  workflowDesc: string;
  workflowCta: string;
  examplesAria: string;
  dawTitle: string;
  dawDesc: string;
  dawCta: string;
  examples: LandingExample[];
  features: LandingFeature[];
  dawItems: [string, string][];
}

export function getLandingCopy(isEn: boolean): LandingCopy {
  if (isEn) {
    return {
      heroLine1: 'Code your',
      heroLine2: 'sound',
      heroPeriod: '.',
      heroIntro: 'Write arrangements, synths, and automation in TypeScript. Rust handles realtime playback, OXP plugins, and WAV/MIDI export.',
      readDocs: 'Read docs',
      copyLabel: 'Copy clone command',
      copiedLabel: 'Clone command copied',
      copyError: 'Select the command above and copy it manually.',
      copyDone: 'Copied to clipboard.',
      sceneAlt: 'Oxitone native GPUI preview displaying transport controls, playlist, piano roll, and mixer.',
      featuresTitle: 'Core architecture',
      workflowTitle: 'Plain TypeScript files, live audio output',
      workflowDesc: 'Keep scores, plugin dependencies, and mix automation in versioned source files with live reload during playback.',
      workflowCta: 'Explore the API',
      examplesAria: 'Oxitone code examples',
      dawTitle: 'Native macOS GPUI DAW',
      dawDesc: 'Open any TypeScript project directly in the desktop app. Edits to notes, clips, and mixer controls stay synchronized with your source files.',
      dawCta: 'DAW & Preview guide',
      examples: [
        {
          label: 'Score',
          lines: [
            'import { Pattern, Project, wavetable } from "oxitone";',
            '',
            'const project = new Project({ seed: 42 });',
            'const keys = project.addChannel({',
            '  instrument: wavetable({ oscA: { wave: "triangle" } }),',
            '});',
            'project.addTrack("Keys").use(keys)',
            '  .add(new Pattern({',
            '    lengthBeats: 4,',
            '    notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }],',
            '  }))',
            '  .at({ bar: 1 });',
            'await project.renderWav({ path: "phrase.wav" });'
          ]
        },
        {
          label: 'OXP Plugins',
          lines: [
            '// oxitone.json',
            '{',
            '  "entry": "src/song.ts",',
            '  "plugins": {',
            '    "dependencies": {',
            '      "acme.gain": "./plugins/acme.gain.oxp"',
            '    },',
            '    "searchPaths": ["./plugins", "@global"]',
            '  }',
            '}'
          ]
        },
        {
          label: 'Automation',
          lines: [
            'import { Project, effect, createAutomationNamespace } from "oxitone";',
            '',
            'const project = new Project().setTempo(140);',
            'const bus = project.addMixerChannel({',
            '  name: "Chords",',
            '  inserts: [',
            '    effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }),',
            '    effect("spreader"),',
            '  ],',
            '});',
            'const auto = createAutomationNamespace();',
            'bus.automate(',
            '  "insert.0.parameter.cutoffHz",',
            '  auto.sine({ periodBeats: 1 }),',
            ');'
          ]
        }
      ],
      features: [
        {
          icon: Cpu,
          title: 'Rust Realtime Engine',
          text: 'TypeScript describes the project; Rust runs graph compilation, CoreAudio playback, and deterministic WAV/MIDI export.',
          href: '/docs/getting-started/concepts',
          label: 'Architecture',
          tone: 'mint'
        },
        {
          icon: Package,
          title: 'OXP 1.0 & Plugin ABI 1.0',
          text: 'All 52 built-ins and third-party Rust/C plugins share Plugin ABI 1.0, packaged as standalone .oxp archives or bundles.',
          href: '/docs/plugins/oxp',
          label: 'OXP guide',
          tone: 'slate'
        },
        {
          icon: Layers,
          title: 'GPUI DAW & WebAssembly',
          text: 'Edit interactively in the macOS GPUI app, or compile the same Rust DSP engine to WebAssembly for browsers.',
          href: '/docs/studio/preview',
          label: 'DAW & Web',
          tone: 'warm'
        }
      ],
      dawItems: [
        ['Playlist & Piano Roll', 'Beat-accurate clip placement, velocity editing, and live reload'],
        ['Mixer & 40 Effects', 'Pre/post-fader sends, sidechains, and built-in stereo DSP'],
        ['Plugin Panels', 'Declarative GPUI layouts for built-ins, .oxp packages, and VST3'],
        ['VS Code Sync', 'Shared editing session, conflict review, and atomic save']
      ]
    };
  }

  return {
    heroLine1: '用代码',
    heroLine2: '创作声音',
    heroPeriod: '。',
    heroIntro: '用 TypeScript 写编曲、音色与自动化，由 Rust 引擎负责实时回放、OXP 插件加载以及 WAV 和 MIDI 导出。',
    readDocs: '阅读文档',
    copyLabel: '复制克隆命令',
    copiedLabel: '已复制克隆命令',
    copyError: '请选中上方命令手动复制。',
    copyDone: '已复制到剪贴板。',
    sceneAlt: 'Oxitone 原生 GPUI 预览界面，展示走带控制、轨道播放列表、钢琴卷帘与混音台。',
    featuresTitle: '核心能力',
    workflowTitle: '清晰的代码工程，实时编译输出',
    workflowDesc: '把乐句、插件依赖和混音自动化保存在普通 TypeScript 文件里，支持 Git 版本管理与播放期热更新。',
    workflowCta: '查看 API 指南',
    examplesAria: 'Oxitone 代码示例',
    dawTitle: 'macOS 原生 GPUI DAW',
    dawDesc: '直接打开你的 TypeScript 工程。在播放列表、钢琴卷帘、混音台或插件面板中的改动会实时同步回源码，保存时写回文件。',
    dawCta: '查看 DAW 文档',
    examples: [
      {
        label: '编曲',
        lines: [
          'import { Pattern, Project, wavetable } from "oxitone";',
          '',
          'const project = new Project({ seed: 42 });',
          'const keys = project.addChannel({',
          '  instrument: wavetable({ oscA: { wave: "triangle" } }),',
          '});',
          'project.addTrack("Keys").use(keys)',
          '  .add(new Pattern({',
          '    lengthBeats: 4,',
          '    notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }],',
          '  }))',
          '  .at({ bar: 1 });',
          'await project.renderWav({ path: "phrase.wav" });'
        ]
      },
      {
        label: 'OXP 插件',
        lines: [
          '// oxitone.json',
          '{',
          '  "entry": "src/song.ts",',
          '  "plugins": {',
          '    "dependencies": {',
          '      "acme.gain": "./plugins/acme.gain.oxp"',
          '    },',
          '    "searchPaths": ["./plugins", "@global"]',
          '  }',
          '}'
        ]
      },
      {
        label: '混音自动化',
        lines: [
          'import { Project, effect, createAutomationNamespace } from "oxitone";',
          '',
          'const project = new Project().setTempo(140);',
          'const bus = project.addMixerChannel({',
          '  name: "Chords",',
          '  inserts: [',
          '    effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6 }),',
          '    effect("spreader"),',
          '  ],',
          '});',
          'const auto = createAutomationNamespace();',
          'bus.automate(',
          '  "insert.0.parameter.cutoffHz",',
          '  auto.sine({ periodBeats: 1 }),',
          ');'
        ]
      }
    ],
    features: [
      {
        icon: Cpu,
        title: 'Rust 实时音频引擎',
        text: 'TypeScript 描述工程，Rust 负责音频图编译、CoreAudio 实时回放以及确定性 WAV 和 MIDI 导出。',
        href: '/docs/getting-started/concepts',
        label: '查看架构',
        tone: 'mint'
      },
      {
        icon: Package,
        title: 'OXP 1.0 与 Plugin ABI 1.0',
        text: '52 款内置插件与第三方 Rust/C 插件共用 Plugin ABI 1.0，支持单文件或目录打包与跨架构分发。',
        href: '/docs/plugins/oxp',
        label: 'OXP 文档',
        tone: 'slate'
      },
      {
        icon: Layers,
        title: '原生 DAW 与 WebAssembly',
        text: '在 macOS GPUI 应用里双向编辑源码，也可把同一套 Rust DSP 编译到浏览器运行。',
        href: '/docs/studio/preview',
        label: 'DAW 与 Web',
        tone: 'warm'
      }
    ],
    dawItems: [
      ['播放列表与钢琴卷帘', '按拍编辑片段、音符力度，保存后即时生效'],
      ['混音台与 40 款效果器', '总线发送、侧链路由与内置立体声效果链'],
      ['插件面板', '内置界面、.oxp 内嵌 ui/panel.json 与 VST3 状态捕获'],
      ['VS Code 联动', '共享编辑会话、冲突检查与原子保存']
    ]
  };
}
