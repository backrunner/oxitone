---
title: "快速开始"
description: "准备本地工具链，构建 Rust 引擎与 TypeScript SDK，并运行离线示例渲染第一段 WAV。"
order: 1
---

## 从一首歌开始

在 Mac 上启动 [Oxitone.app](/docs/studio/preview)。选 **New project…**（⌘N）可以把音乐和源码保存在一个 `.oxi` 文件里。想用外部编辑器直接改文件，选 **New TypeScript folder…**（⇧⌘N）。欢迎页默认选中 **Four notes**，两种格式都会打开一段四音符旋律。

1. 按 **⌘E** 打开 Code，在 `song.ts` 把第一个 `pitch: 60` 改成 `pitch: 61`。钢琴窗会同步显示新音高。
2. 在钢琴窗把这个音符再向上拖一个半音，代码里的值会变成 `62`。也可以修改标题栏的 BPM，观察 `setTempo` 的变化。
3. 按 **⌘S** 保存。若代码报错，上一次有效的编排仍会保留，修正后再按 **⌘S**。

试试在编排栏点 **+ Pattern**。钢琴窗会切换到新乐句，显示 **Unplaced**。画几个音符，观察代码里的 `notes` 数组。用绘制工具在 Melody 轨道第二小节单击，乐句就会加入编排。

在 Code 里按 **⇧⌘E** 聚焦文件树，用方向键展开目录，回车打开文件。按 **⌘P** 可以直接搜索路径，包括折叠目录里的文件。点击 **+** 可在当前源码所在目录新建模块。目录工程也能识别外部编辑器保存到 `src/` 下的新模块。想体验完整编曲，可以在欢迎页打开 **Glass Harbor** 的副本。

装好 Oxitone CLI 和 VS Code 扩展后，在受信任的工作区里运行 **Oxitone: New Project**。选好格式和保存位置后，DAW 和关联的 `src/song.ts` 标签页会一起打开。在关联标签页里改代码，保存前就能看到 DAW 更新。

用当前仓库构建的 CLI 也能新建单文件工程。要查看其中的 TypeScript 和素材，可以解包到新目录。

```sh
oxitone init draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
```

打包和解包不会执行歌曲。打开、预览或导出会运行工程代码，请只运行可信来源的工程。

## 用 CLI 创建 TypeScript 目录

macOS 上安装 Node.js 24+ 和当前版 Oxitone CLI 后，在新目录或空目录创建工程。
可以在终端运行 `oxitone create`，选择目录或单文件、起始模板和速度。提供路径就能跳过提问。
CLI 自带 SDK。在可信的新工程目录里运行 `oxitone render` 会离线生成 `song.wav`。
重复运行时新文件名会带上序号，保留已有版本。

```sh
oxitone create my-song
cd my-song
oxitone project check .
oxitone render
oxitone export-midi src/song.ts song.mid
oxitone daw .
```

从空白开始，在欢迎页选 **Empty** 再新建文件或目录。用命令行可以运行 `oxitone create blank --template empty` 和 `oxitone daw blank`。点击编排区的 **+ Instrument track**，第一小节会放好四拍乐句。在钢琴窗画入第一个音符后就能保存和导出。

编辑 `src/song.ts` 即可修改旋律。命令会执行指定的入口文件，请只打开可信源码。
运行 `pnpm install` 或 `npm install` 可安装编辑器类型和项目本地的 CLI。
用 0.1.1 创建的独立工程中，如果 pnpm 12 提示 esbuild 触发了 `ERR_PNPM_IGNORED_BUILDS`，
请运行 `pnpm approve-builds '!esbuild'` 后重新执行 `pnpm install`。
这样会禁用安装脚本，直接使用 macOS 平台包中的二进制文件。

## 从源码构建的环境要求

在 macOS 13+ 上安装：

- Node.js 24+（可选同时安装 Bun 1.3.14+ 或 Deno 2.9.8+）
- pnpm 12.31.0（与根 `package.json` 中的 `packageManager` 字段保持一致）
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
