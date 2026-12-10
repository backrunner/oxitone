---
title: "原生 DAW 与多端运行"
description: "同一份 Oxitone TypeScript 工程如何在 macOS 原生 GPUI DAW、浏览器 WebAssembly 与无头命令行环境中运行。"
order: 1
---

同一份 TypeScript 音乐工程无需改写，即可在桌面原生应用、浏览器和无头命令行中运行：

| 运行方式 | 底层实现 | 适用场景 |
| --- | --- | --- |
| **[原生预览与 GPUI DAW](/docs/studio/preview)** | Rust + GPUI + CoreAudio + Document Service | 在 macOS 桌面应用中浏览轨道、钢琴卷帘、混音台和示波器，并以 `DAW <=> Code` 方式双向编辑并保存 TypeScript 源文件 |
| **[浏览器与 WebAssembly](/docs/studio/web)** | `wasm32-unknown-unknown` + Worker + SharedArrayBuffer + AudioWorklet | 在浏览器中执行同一套 Rust DSP，支持实时播放、热更新与内存 WAV/MIDI 导出 |
| **CLI 与无头运行时** | Node 24+ / Bun 1.3.14+ / Deno 2.9.8+ | 批量母带渲染、分轨 Stems 导出、CI 回归检查与单文件 ESM 工程构建 |

## 详细文档

- [原生预览与 GPUI DAW](/docs/studio/preview)
- [浏览器与 WebAssembly](/docs/studio/web)
