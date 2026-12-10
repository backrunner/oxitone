---
title: "快速开始"
description: "准备开发环境、构建原生引擎与 TypeScript SDK，并渲染你的第一段波表合成器 WAV 与离线示例。"
order: 1
---

本指南带你从检出代码开始，构建 Rust 原生音频引擎与 TypeScript SDK，并在不打开扬声器的前提下渲染出第一段确定性 WAV 文件。

## 环境准备

在 macOS 13+ 上安装以下工具：

- **Node.js 24+**（或同时使用 Bun 1.3.14+ / Deno 2.9.8+）
- **pnpm 12.3.4**（与仓库 `package.json` 中 `packageManager` 一致）
- **Rust stable**（含 `rustfmt`；若构建 Wasm 还需 `wasm32-unknown-unknown` target）
- **Xcode Command Line Tools**

## 检出与构建

```sh
git clone https://github.com/backrunner/oxitone.git
cd oxitone
pnpm install --frozen-lockfile
pnpm build:native
pnpm build
pnpm example
```

`pnpm example` 会运行离线示例 `examples/offline`：创建一段合成器乐句、导出标准 MIDI 与便携工程，将渲染结果作为采样切片重新导入并通过变速斜坡回放，最后校验保存与重新加载生成的 WAV 字节完全一致。所有输出保存在 `target/examples/offline`，无需音频输出设备。

## 编写你的第一段作品

统一入口包为 `oxitone`（同时保留 `@oxitone/*` 子包）：

```ts
import { Pattern, Project, effect, wavetable } from "oxitone";

const project = new Project({ name: "First Phrase", seed: 42 });
project.setTempo(124);

const keys = project.addChannel({
  name: "Keys",
  instrument: wavetable({
    oscA: { bank: "analog", position: 0.25, unison: 5, detune: 14 },
    filter: { type: "lowpass", cutoff: 5200 },
    amp: { attack: 0.01, decay: 0.25, sustain: 0.65, release: 0.18 },
  }),
  inserts: [effect("reverb", { decaySeconds: 1.8 }, { mix: 0.22 })],
});

project
  .addTrack("Lead")
  .use(keys)
  .add(
    new Pattern({
      lengthBeats: 4,
      notes: [
        { pitch: 60, start: 0, duration: 0.75, velocity: 0.82 },
        { pitch: 64, start: 1, duration: 0.75, velocity: 0.78 },
        { pitch: 67, start: 2, duration: 1.5, velocity: 0.85 },
      ],
    }),
  )
  .at({ bar: 1 });

await project.renderWav({ path: "phrase.wav", tailSeconds: 0.5 });
```

若需要实时监听设备回放，可调用 `const session = await project.play()`，并在结束后 `await session.dispose()`。

## 在 Bun 与 Deno 中运行

同一个构建产物可直接运行在 **Node.js 24+**、**Bun 1.3.14+** 与 **Deno 2.9.8+** 上，并产出逐字节一致的 WAV 与 MIDI：

```sh
bun run --bun examples/offline/dist/index.js target/examples/bun
deno run --node-modules-dir=manual --allow-read --allow-write=target/examples/deno --allow-ffi \
  examples/offline/dist/index.js target/examples/deno
```

> 纯声明式编曲在 Deno 下无需 `--allow-ffi`；仅在编译原生音频图与导出音频时需要 FFI 权限。

## 启动原生 GPUI DAW

```sh
pnpm build:preview
pnpm install:cli
oxitone daw examples/offline/src/preview.ts
```

界面默认以停止状态打开；按 `Space` 或点击 Play 开始监听，编辑任意音符或推子后保存即可直接写回 TypeScript 源文件。

## 下一步

- 深入理解音频图与时间模型：[架构与核心概念](/docs/getting-started/concepts)
- 体验 43 轨大型编曲与动态插件示例：[旗舰示例项目](/docs/getting-started/examples)
- 学习独立插件打包与分发：[OXP 1.0 打包与分发](/docs/plugins/oxp)
