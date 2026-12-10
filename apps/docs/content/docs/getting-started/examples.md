---
title: "示例项目"
description: "仓库内置的四个完整示例：After the Horizon（43 轨编曲）、Midnight Circuit（动态插件）、Offline 与 Web 浏览器演示。"
order: 3
---

仓库的 `examples/` 目录包含四个可直接运行的工程，覆盖从单轨离线渲染到 43 轨完整混音及浏览器播放等常见场景，同时也是回归与性能验证用例。

## 1. After the Horizon（43 轨 Melodic Dubstep）

这是一首完整的 3 分钟、112 小节编曲工程，包含 43 条轨道、24 条混音总线、多层波表合成器、CC BY 4.0 双麦克风三角钢琴采样、公共领域弦乐/吉他/鼓组录音以及 Circuit 动态鼓机插件。

```sh
# 下载并校验所需音色包，同时构建本地鼓机插件
pnpm example:horizon:prepare

# 渲染完整母带 WAV 与 MIDI 到 target/examples/after-the-horizon
pnpm example:horizon

# 导出全部分轨 Stems
pnpm example:horizon:stems

# 在 macOS 原生 DAW 中打开工程
pnpm daw examples/after-the-horizon/src/song.ts
```

### 纯 `.oxp` 模式验证（`loadBuiltins: false`）

*After the Horizon* 同时用于验证 OXP 1.0 的完全解耦加载。先将全部 54 个内置和示例插件打包为独立 `.oxp`，再在禁用编译期内置插件（`loadBuiltins: false`）的模式下渲染：

```sh
pnpm build:oxp --all
pnpm example:horizon
```

纯 `.oxp` 模式与默认内置模式输出的完整母带 WAV，其 SHA-256 校验值完全一致。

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
