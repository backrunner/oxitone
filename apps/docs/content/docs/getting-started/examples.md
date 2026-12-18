---
title: "示例项目"
description: "仓库内置的四个完整示例：After the Horizon（50 轨编曲）、Midnight Circuit（动态插件）、Offline 与 Web 浏览器演示。"
order: 3
---

想先试用原生工作区，可以打开 [Oxitone.app](/docs/studio/preview)，选择 **Glass Harbor** 保存一个可编辑的 `.oxi` 副本。这个 24 小节的八轨示例只使用内置音源和效果器。

仓库的 `examples/` 目录另有四个可直接运行的工程，覆盖从单轨离线渲染到 50 轨完整混音及浏览器播放等常见场景，同时也是回归与性能验证用例。

## 1. After the Horizon（50 轨 Melodic Dubstep）

这是一首完整的 3 分钟、112 小节编曲工程，包含 50 条轨道、25 条混音总线、多层波表合成器、CC BY 4.0 双麦克风三角钢琴采样、公共领域弦乐/吉他/鼓组录音以及 Circuit 动态鼓机插件。

```sh
# 下载并校验音色包，构建工程使用的独立插件
pnpm example:horizon:prepare

# 渲染完整母带 WAV 与 MIDI 到 target/examples/after-the-horizon
pnpm example:horizon

# 在 macOS 原生 DAW 中打开工程
pnpm daw examples/after-the-horizon/src/song.ts
```

### 检查母带

默认只渲染一份立体声母带 WAV。通过程序调用 `renderWav` 时，`stems` 默认为 `"none"`。可在 `report.json` 中检查综合响度、真峰值和各段动态。需要单独检查混音总线时，再运行 `pnpm example:horizon:stems` 导出七个片段的分轨。

准备步骤会构建工程实际使用的独立 `.oxp` 插件并记录哈希值。原生渲染时禁用内置插件（`loadBuiltins: false`），逐个检查插件格式和故障次数。新增插件后请重新运行准备步骤。

## 2. Midnight Circuit（动态 Rust / C 插件）

一首 16 小节电子乐工程，现场编译一个 Rust 鼓机动态库和一个 C 增益效果器，演示动态插件的参数、自动化、总线发送与侧链压缩。不需要下载任何外部采样，产物输出到 `target/examples/drum-machine`：

```sh
pnpm example:drums
pnpm preview examples/drum-machine/src/preview/song.ts
pnpm preview examples/drum-machine/src/preview/mixer.ts
```

## 3. Offline（持久化与采样切片）

演示 `Project.save` / `Project.load` 便携工程读写、采样缓存以及切片器（Slicer）跟随变速曲线重采样的确定性验证：

```sh
pnpm example
```

## 4. Web（浏览器 Wasm 播放）

在浏览器中运行同一套 Rust 音频引擎，支持实时示波器、源码热更新与 WAV 导出：

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

完成 *After the Horizon* 的准备步骤后，也可以运行 `pnpm example:horizon:wasm` 检查它在 Wasm 下的完整渲染结果。
