---
title: "统一插件架构与 ABI v3"
description: "Oxitone 如何通过统一的 Plugin ABI v3 契约与 OXP 1.0 打包标准，将全部 52 款一等内置插件与第三方 Rust/C 插件彻底解耦。"
order: 1
---

Oxitone 围绕两套对齐的开放标准构建音频插件生态，使 **所有音源、效果器与可视化分析器** 与主引擎彻底解耦，同时继续完整支持 `DAW <=> Code` 双向源码编辑：

- **[Plugin ABI v3](/docs/plugins/oxp)**（`include/oxitone_plugin.h`、`oxitone-plugin` crate）：统一 C ABI 入口符号 `oxitone_plugin_entry_v3`，同时覆盖第三方 Rust/C 插件与全部 **52 款内置插件**（7 款音源、40 款立体声效果器、5 款 DAW 可视化分析器）。
- **[OXP 1.0 插件标准](/docs/plugins/oxp)**（`@oxitone/oxp`、`oxitone/oxp`、`oxitone-oxp` crate、`oxitone oxp ...` CLI）：单插件独立打包与分发规范，支持固实二进制容器 `OXP1` 与同构目录包 `*.oxp/`、跨架构二进制目标、内嵌 `ui/panel.json` 面板与自动 TypeScript 类型生成。
- **[插件面板与声明式 UI](/docs/plugins/plugin-ui)**：内置插件、`.oxp` 独立包与原生动态库共享同一套声明式 GPUI 界面 Schema。

## ABI v3 核心能力

与早期 v1/v2 相比，Plugin ABI v3 是一套面向现代 DAW 音频图的完备标准：

| 特性 | 说明 |
| --- | --- |
| **统一入口点** | 导出 `oxitone_plugin_entry_v3`，声明 `abiMajor: 3`、插件标识、版本、I/O 声道布局与参数描述符 |
| **14 项能力标志** | 显式声明采样资源、动态租约、侧链输入、传输时钟、延迟前瞻（lookahead）、结构化状态、可视化探针、校验钩子等能力 |
| **扩展采样视图 (`OxiResourceViewV3`)** | 传递音频采样帧、循环区间（`loop_start_frames` / `loop_end_frames`）与动态多资源租约 |
| **宿主走带时钟 (`OxiTransportInfoV3`)** | 实时传递拍速（BPM）、拍号、当前播放拍位置与走带状态，支持拍同步 LFO / Delay / Arpeggio |
| **静态校验与前瞻同步** | 提供 `validate_config` 与 `sync_lookahead_frames`，在图编译期即完成参数/状态校验与 PDC 延迟补偿 |
| **零依赖 Rust SDK** | `crates/plugin`（`oxitone-plugin`）提供安全封装、参数描述宏与实时断言工具，无需依赖宿主内部实现 |

## 内置插件与 `loadBuiltins` 解耦开关

引擎默认内置注册全部 52 款一等插件（`loadBuiltins: true`），开箱即可零配置运行；同时每款内置插件都可以经由 `crates/oxp-builtin` 独立编译为标准 `.oxp` 包（`pnpm build:oxp --all` 共生成 54 个独立 `.oxp`）。

当你希望以 **纯 `.oxp` 插件宿主模式** 运行时，只需传入 `loadBuiltins: false`：

```ts
import { Project } from "oxitone";

const project = new Project();
// 禁用编译期内置注册，所有插件（含一等音源与效果器）均从项目/全局 .oxp 解析并加载
await project.renderWav({
  path: "out.wav",
  loadBuiltins: false,
});
```

该模式已在 43 轨旗舰工程 *After the Horizon* 上验证通过，输出与内置直连模式保持 **SHA-256 逐比特完全一致**。

## 继续阅读

- [OXP 1.0 打包、跨架构分发与 `oxitone.json` 解析](/docs/plugins/oxp)
- [插件面板与声明式 GPUI 界面 (`ui/panel.json`)](/docs/plugins/plugin-ui)
- [40 款内置立体声效果器目录](/docs/reference/effects)
