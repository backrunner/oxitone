---
title: "工作室与多端运行"
description: "探索 Oxitone 的两大运行与交互表面：macOS 原生 GPUI 双向 DAW 与浏览器 WebAssembly 音频引擎。"
order: 1
---

同一份 TypeScript 编曲工程可以无修改运行在多种环境与交互表面之上：

| 目标表面 | 核心技术 | 典型用途 |
| --- | --- | --- |
| **[GPUI 原生预览与 DAW](/docs/studio/preview)** | Rust + GPUI + CoreAudio + Document Service | 在 macOS 原生窗口中查看播放列表、钢琴卷帘、混音台与示波器，并以 `DAW <=> Code` 模式双向编辑并保存 TypeScript 源文件 |
| **[浏览器与 WebAssembly](/docs/studio/web)** | `wasm32-unknown-unknown` + Worker + SharedArrayBuffer + AudioWorklet | 在浏览器中运行同一套 Rust 音频图与 DSP，支持实时监听、热更新与内存 WAV/MIDI 导出 |
| **CLI 与无头运行时** | Node 24+ / Bun 1.3.14+ / Deno 2.9.8+ | 自动化母带渲染、分轨 Stems 导出、CI 确定性回归与单文件 ESM 工程构建 |

## 下一步

- 启动与使用原生工作室：[GPUI 原生预览与 DAW](/docs/studio/preview)
- 构建与集成浏览器音频：[浏览器与 WebAssembly](/docs/studio/web)
