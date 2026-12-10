---
title: "旗舰示例项目"
description: "探索 Oxitone 内置的四个完整示例：After the Horizon（43 轨大型编曲）、Midnight Circuit（动态插件）、Offline 与 Web 演示。"
order: 3
---

仓库 `examples/` 目录内置了四个不同规模与目标平台的真实工程，既可作为学习范例，也作为回归与性能验证基线。

## 1. After the Horizon（43 轨 Melodic Dubstep）

*After the Horizon* 是一首完整的 3 分钟、112 小节 Melodic Dubstep 作品，包含 **43 条轨道、24 条混音总线**、多层原生波表合成器、CC BY 4.0 双麦克风三角钢琴采样、公共领域弦乐/吉他/鼓组采样以及动态 Circuit 鼓机插件。

```sh
# 准备采样与本地鼓机插件
pnpm example:horizon:prepare

# 渲染完整母带 WAV 与 MIDI 到 target/examples/after-the-horizon
pnpm example:horizon

# 导出全部分轨 Stems
pnpm example:horizon:stems

# 在原生 GPUI DAW 中打开并实时编辑
pnpm daw examples/after-the-horizon/src/song.ts
```

### 纯 `.oxp` 解耦运行验证（`loadBuiltins: false`）

*After the Horizon* 同时验证了 OXP 1.0 的完全解耦模式：先将全部 54 个一等内置与示例插件打包为独立 `.oxp`，再在禁用内置注册（`loadBuiltins: false`）的前提下仅通过 `.oxp` 加载执行：

```sh
pnpm build:oxp --all
pnpm example:horizon
```

在内置直连模式与纯 `.oxp` 解耦模式下，完整 3 分钟母带 WAV 输出保持 **SHA-256 逐比特完全一致**。

## 2. Midnight Circuit（动态 Rust / C 插件编曲）

*Midnight Circuit* 是一首 16 小节电子乐作品，构建了一个本地 Rust 鼓机动态库和一个 C 增益效果器，演示了动态插件参数、自动化路径、总线发送与侧链压缩：

```sh
pnpm example:drums
# 在预览界面中查看编曲或混音发送版本
pnpm preview examples/drum-machine/src/preview/song.ts
pnpm preview examples/drum-machine/src/preview/mixer.ts
```

无需任何外部采样下载，产物输出在 `target/examples/drum-machine`。

## 3. Offline（离线渲染与采样切片）

演示 `Project` 持久化、便携采样缓存、切片器（Slicer）变速同步与确定性字节校验：

```sh
pnpm example
```

## 4. Web（浏览器 Wasm + AudioWorklet）

在浏览器中运行与原生完全一致的 Rust DSP 引擎，包含实时示波器、源码热更新与 WAV 下载：

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

也可在运行完 *After the Horizon* 准备步骤后，执行 `pnpm example:horizon:wasm` 验证其完整 Wasm 渲染产物。
