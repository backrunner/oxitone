---
title: "欢迎来到 Oxitone"
description: "Oxitone 声音工程手册：从 TypeScript 编曲、Rust 实时音频引擎、OXP 1.0 插件标准，到原生 GPUI DAW 与 WebAssembly 运行。"
order: 0
---

**Oxitone** 是一个由 **Rust 实时音频引擎** 驱动的 **TypeScript 音乐编曲 SDK**。你在 TypeScript 中以声明式代码编写音符、合成器、采样、效果链与自动化曲线；Rust 负责音频图编译、样本级调度、CoreAudio 实时回放、离线 WAV 渲染以及标准 MIDI 导出。

原生音频回调中 **绝不运行 JavaScript**；浏览器端的 Web Audio Worklet 也仅从共享内存复制已渲染的 PCM 帧。

## 从这里开始

| 你想做什么 | 推荐入口 |
| --- | --- |
| 第一次接触，跑通离线示例与合成器渲染 | [快速开始](/docs/getting-started) |
| 理解 TypeScript 声明层与 Rust 实时层边界 | [架构与核心概念](/docs/getting-started/concepts) |
| 运行 *After the Horizon* 等旗舰编曲示例 | [旗舰示例项目](/docs/getting-started/examples) |
| 了解统一 Plugin ABI v3 与 52 款内置插件 | [插件架构总览](/docs/plugins) |
| 将音源/效果器独立打包为 `.oxp` 并跨架构分发 | [OXP 1.0 打包与分发](/docs/plugins/oxp) |
| 编写或定制 GPUI 声明式插件界面 (`ui/panel.json`) | [插件面板与声明式 UI](/docs/plugins/plugin-ui) |
| 启动原生 GPUI DAW，体验 `DAW <=> Code` 双向编辑 | [GPUI 原生预览与 DAW](/docs/studio/preview) |
| 在浏览器与 WebAssembly 环境中运行同一套 DSP | [浏览器与 WebAssembly](/docs/studio/web) |
| 查阅核心 API、40 款立体声效果器与迁移说明 | [API 指南](/docs/reference/api) · [效果器目录](/docs/reference/effects) · [迁移说明](/docs/reference/migrations) |

## 三项核心架构不变量

**声明与实时严格分离。** TypeScript 仅构建版本化、可序列化的项目快照与编辑指令；Rust 引擎独占音频图编译、声音合成、样本解码、混音与 I/O。音频回调满足无内存分配、无锁、无阻塞、无 N-API 调用。

**统一的插件与分发标准（ABI v3 + OXP 1.0）。** 所有 52 款一等内置插件（7 款音源、40 款效果器、5 款 DAW 可视化分析器）与第三方 Rust/C 插件全部建立在统一 ABI v3 契约之上，并可独立打包为单文件固实 `OXP1` 或同构目录包 `*.oxp/`，通过 `oxitone.json` 实现类似 Node.js 的项目级与全局依赖解析。

**代码即真相的双向 DAW（DAW <=> Code）。** `oxitone daw` 在 macOS 上提供基于 GPUI 的原生工作室界面。在钢琴卷帘、播放列表、混音台或插件面板中的每一次推拉操作，都会作为原子源码事务同步回你的 TypeScript 文件，并共享日志化撤销与重做。

## 平台与版本说明

- **目标平台**：macOS 13+（Apple Silicon 主力开发，Intel 同等纳入 CI 矩阵）；Rust DSP 核心同时支持 `wasm32-unknown-unknown` 浏览器与 Wasm 运行时。
- **运行环境**：完整支持 **Node.js 24+**、**Bun 1.3.14+** 与 **Deno 2.9.8+**，共享同一套 npm 入口与宿主原生插件。
- **双语文档**：本手册同时维护简体中文与英文（[English](/docs/en)），英文参考页直接同步自仓库 `docs/*.md` 源文件，确保与代码实现零漂移。
