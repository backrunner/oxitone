---
title: "插件架构与 ABI v3"
description: "Oxitone 如何通过统一的 Plugin ABI v3 接口与 OXP 1.0 打包格式，让全部 52 款内置插件和第三方插件共享同一套运行与分发机制。"
order: 1
---

Oxitone 的音源、效果器和分析可视化器全部基于两套配套标准开发，既可以让插件脱离主程序独立分发，也能完整保持 `DAW <=> Code` 双向源码编辑：

- **[Plugin ABI v3](/docs/plugins/oxp)**（`include/oxitone_plugin.h`、`oxitone-plugin` crate）：统一的 C ABI 入口 `oxitone_plugin_entry_v3`。第三方 Rust/C 插件和全部 52 款内置插件（7 款音源、40 款立体声效果器、5 款 DAW 可视化器）都实现同一套接口。
- **[OXP 1.0 打包标准](/docs/plugins/oxp)**（`@oxitone/oxp`、`oxitone/oxp`、`oxitone-oxp` crate、`oxitone oxp ...` CLI）：单插件打包和分发格式，支持自定义单文件容器 `OXP1` 和同构目录包 `*.oxp/`，内含跨架构二进制、声明式 `ui/panel.json` 以及自动生成的 TypeScript 类型定义。
- **[插件面板与声明式 UI](/docs/plugins/plugin-ui)**：内置插件、`.oxp` 包与动态库共用同一套 GPUI 面板 Schema。

## ABI v3 接口能力

相比早期 v1/v2，Plugin ABI v3 把音源、效果器和可视化器所需的宿主能力统一到了一个接口版本中：

| 能力 | 说明 |
| --- | --- |
| 统一入口符号 | 导出 `oxitone_plugin_entry_v3`，声明 `abiMajor: 3`、插件 ID、版本、声道布局与参数列表 |
| 14 项能力标志 | 明确声明插件是否需要采样资源、动态资源租约、侧链输入、走带时钟、前瞻延迟、结构化状态、可视化探针或配置校验 |
| 扩展采样视图 (`OxiResourceViewV3`) | 向插件传递 PCM 采样帧、循环点区间（`loop_start_frames` / `loop_end_frames`）以及动态多资源租约 |
| 走带时钟 (`OxiTransportInfoV3`) | 实时提供当前 BPM、拍号、拍位置和播放状态，供拍同步 LFO、Delay 或音序器使用 |
| 编译期校验与延迟同步 | 提供 `validate_config` 与 `sync_lookahead_frames`，在构建音频图时完成参数校验与延迟补偿（PDC） |
| 零宿主依赖 Rust SDK | `crates/plugin`（`oxitone-plugin`）提供安全的 Rust 封装与参数描述辅助工具，不依赖主引擎内部类型 |

## 内置插件与 `loadBuiltins`

默认情况下，引擎会自动注册编译在内部的 52 款插件（`loadBuiltins: true`），开箱即可使用。同时，每一款内置插件也都可以通过 `crates/oxp-builtin` 单独编译成 `.oxp` 包（运行 `pnpm build:oxp --all` 可生成全部 54 个独立 `.oxp`）。

如果需要完全通过外部 `.oxp` 插件运行工程，传入 `loadBuiltins: false` 即可关闭编译期内置注册：

```ts
import { Project } from "oxitone";

const project = new Project();
// 关闭内置注册后，包括内置音源与效果器在内的所有插件均从项目或全局 .oxp 加载
await project.renderWav({
  path: "out.wav",
  loadBuiltins: false,
});
```

43 轨示例工程 *After the Horizon* 已在 `loadBuiltins: false` 下完整验证通过，输出母带 WAV 与默认模式逐字节一致。

## 相关文档

- [OXP 1.0 打包、跨架构分发与 `oxitone.json` 解析](/docs/plugins/oxp)
- [插件面板与声明式界面 (`ui/panel.json`)](/docs/plugins/plugin-ui)
- [40 款内置立体声效果器目录](/docs/reference/effects)
