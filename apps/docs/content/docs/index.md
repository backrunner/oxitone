---
title: "Oxitone 文档"
description: "Oxitone 使用指南与技术参考：TypeScript 编曲、Rust 实时音频引擎、OXP 1.0 插件标准、macOS 原生 DAW 与 WebAssembly 运行。"
order: 0
---

Oxitone 是一套用 TypeScript 写音乐工程、由 Rust 实时音频引擎执行渲染的音频开发工具。你可以在 TypeScript 中组织音符、波表与采样乐器、效果链、总线路由和自动化曲线，随后交给 Rust 引擎完成音频图编译、实时回放、离线 WAV 渲染和 MIDI 导出。

整个运行链路里，原生音频回调不会执行任何 JavaScript；在浏览器中，Web Audio Worklet 也只负责从共享内存复制已渲染好的 PCM 数据。

## 文档导航

| 使用场景 | 对应文档 |
| --- | --- |
| 搭建环境，运行离线示例并渲染第一段 WAV | [快速开始](/docs/getting-started) |
| 理解 TypeScript 与 Rust 的职责划分、时间模型与热更新机制 | [架构与核心概念](/docs/getting-started/concepts) |
| 运行 *After the Horizon*、*Midnight Circuit* 等完整示例工程 | [示例项目](/docs/getting-started/examples) |
| 了解统一 Plugin ABI 1.0 以及 `loadBuiltins` 解耦运行方式 | [插件架构](/docs/plugins) |
| 打包、校验并分发独立的 `.oxp` 插件，配置 `oxitone.json` | [OXP 1.0 打包与分发](/docs/plugins/oxp) |
| 使用插件面板交互编辑，或编写声明式 `ui/panel.json` | [插件面板与声明式 UI](/docs/plugins/plugin-ui) |
| 启动 macOS 原生 GPUI 预览与双向同步 DAW | [原生预览与 DAW](/docs/studio/preview) |
| 将 Rust 引擎编译为 WebAssembly 并在浏览器中运行 | [浏览器与 WebAssembly](/docs/studio/web) |
| 查阅 SDK API、40 款立体声效果器列表与版本迁移记录 | [API 指南](/docs/reference/api) · [效果器目录](/docs/reference/effects) · [迁移说明](/docs/reference/migrations) |

## 核心设计原则

**编曲描述与音频执行分离。** TypeScript 只负责构造工程对象并输出版本化的项目快照，不直接参与采样级 DSP 计算。Rust 引擎接管音频图编译、声音合成、样本解码、混音和设备 I/O；实时回调线程保证不分配内存、不加锁、不阻塞，也不调用 N-API。

**内置与第三方共用一套插件标准。** 全部 52 款内置插件（7 款音源、40 款立体声效果器、5 款分析可视化器）和第三方 Rust/C 插件都实现同一套 Plugin ABI 1.0 接口。每个插件都可以按 OXP 1.0 标准单独打包为单文件（`OXP1`）或目录包（`*.oxp/`），并通过 `oxitone.json` 在项目内或全局解析加载。

**界面编辑直接同步到 TypeScript 源码。** 在 macOS 上，运行 `oxitone daw` 可以打开基于 GPUI 的原生 DAW。你在播放列表、钢琴卷帘、混音台或插件面板中所做的修改，会通过 Document Service 实时同步到 TypeScript 草稿；保存时原子写回源文件，并与代码编辑共享撤销和重做历史。

## 平台与语言说明

- **支持平台**：原生桌面与音频 I/O 以 macOS 13+ 为目标（Apple Silicon 为主要开发平台，Intel 同步在 CI 矩阵中构建与测试）；Rust DSP 核心同时支持 `wasm32-unknown-unknown`。
- **JavaScript 运行时**：同时支持 Node.js 24+、Bun 1.3.14+ 与 Deno 2.9.8+，共用相同的 npm 入口和宿主机原生扩展。
- **中英文同步**：本站在构建时直接从仓库 `docs/*.md` 同步英文技术文档，并与中文文档一一对应；每页底部均附有对应的 GitHub 源文件链接。
