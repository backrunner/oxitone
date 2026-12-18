---
title: "快速开始"
description: "准备本地工具链，构建 Rust 引擎与 TypeScript SDK，并运行离线示例渲染第一段 WAV。"
order: 1
---

## 从一首歌开始

在 Mac 上启动 [Oxitone.app](/docs/studio/preview)，选择 **Glass Harbor**，把示例保存到自己的文件夹。点击第一轨左侧的波形图标，试着拖动 **Position** 改变音色。按 ⌘S 后，你可以用同一个 `.oxi` 文件继续编辑。

用当前仓库构建的 CLI 也能新建单文件工程。要查看其中的 TypeScript 和素材，可以解包到新目录。

```sh
oxitone init draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
```

打包和解包不会执行歌曲。打开、预览或导出会运行工程代码，请只运行可信来源的工程。

## 用 CLI 创建 TypeScript 目录

macOS 上安装 Node.js 24+ 和 Oxitone CLI 0.1.1 或更高版本后，在新目录或空目录创建工程。
CLI 自带 SDK，第一次导出可以离线完成。

```sh
oxitone init my-song
cd my-song
oxitone project check .
oxitone render src/song.ts song.wav
oxitone export-midi src/song.ts song.mid
oxitone daw .
```

编辑 `src/song.ts` 即可修改旋律。命令会执行指定的入口文件，请只打开可信源码。
运行 `pnpm install` 或 `npm install` 可安装编辑器类型和项目本地的 CLI。
用 0.1.1 创建的独立工程中，如果 pnpm 12 提示 esbuild 触发了 `ERR_PNPM_IGNORED_BUILDS`，
请运行 `pnpm approve-builds '!esbuild'` 后重新执行 `pnpm install`。
这样会禁用安装脚本，直接使用 macOS 平台包中的二进制文件。

## 从源码构建的环境要求

在 macOS 13+ 上安装：

- Node.js 24+（可选同时安装 Bun 1.3.14+ 或 Deno 2.9.8+）
- pnpm 12.3.4（与根 `package.json` 中的 `packageManager` 字段保持一致）
- Rust stable 工具链及 `rustfmt`（如需编译浏览器版本，还需 `wasm32-unknown-unknown` target）
- Xcode Command Line Tools

## 检出并构建工作区

```sh
git clone --recurse-submodules https://github.com/backrunner/oxitone.git
cd oxitone
pnpm install --frozen-lockfile
pnpm build:native
pnpm build
pnpm example
```

最后的 `pnpm example` 会运行 `examples/offline`：生成一段波表合成器乐句，导出标准 MIDI 和便携工程文件，把渲染出来的音频重新作为采样切片导入并施加变速曲线回放，最后核对保存再加载后的 WAV 字节完全一致。输出文件位于 `target/examples/offline`。

## 渲染第一段合成器音频

普通编曲项目只需从统一入口 `oxitone` 导入所需模块（各 `@oxitone/*` 子包也保持可用）：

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

如果需要直接通过音频设备实时回放，调用 `const session = await project.play()`，结束后再调用 `await session.dispose()` 释放会话。

## 在 Bun 与 Deno 中运行

同一份构建产物可以直接在 Bun 和 Deno 下运行，并产出逐字节一致的 WAV 和 MIDI：

```sh
bun run --bun examples/offline/dist/index.js target/examples/bun
deno run --node-modules-dir=manual --allow-read --allow-write=target/examples/deno --allow-ffi \
  examples/offline/dist/index.js target/examples/deno
```

在 Deno 下，如果只构造工程快照而不调用原生引擎，无需开启 `--allow-ffi`；只有编译音频图和导出音频时才需要 FFI 权限。

## 打开 macOS 原生 DAW

在装好依赖的仓库根目录，使用带许可证的独立 Node.js 24+ 发行版构建应用。

```sh
pnpm build:daw
open target/release/Oxitone.app
```

应用内可用 ⌘N 新建单文件、⇧⌘N 新建目录。要从终端启动编辑器并直接打开源码，可以使用以下命令。

```sh
pnpm build:preview
pnpm install:cli
oxitone daw examples/offline/src/preview.ts
```

窗口默认以停止状态打开。按 `Space` 或点击 Play 开始播放。修改音符、片段或混音台参数后按保存，变更会写回对应的 TypeScript 文件。

## 相关文档

- 了解双层架构与时间模型：[架构与核心概念](/docs/getting-started/concepts)
- 运行大型编曲与动态插件示例：[示例项目](/docs/getting-started/examples)
- 打包并加载独立插件：[OXP 打包与分发](/docs/plugins/oxp)
